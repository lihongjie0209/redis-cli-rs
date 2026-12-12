// Test-only child-side console verification and owned program exit receipt.
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
public static class ConsoleChild {
    [DllImport("kernel32.dll")] static extern IntPtr GetStdHandle(int which);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool GetConsoleMode(IntPtr handle,out uint mode);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr CreateFileW(string name,uint access,uint share,IntPtr security,uint creation,uint flags,IntPtr template);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool SetStdHandle(int which,IntPtr handle);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool SetConsoleMode(IntPtr handle,uint mode);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool SetHandleInformation(IntPtr handle,uint mask,uint flags);
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] struct STARTUPINFO {
        public int cb; public string reserved,desktop,title;
        public int x,y,xSize,ySize,xChars,yChars,fill,flags;
        public short show,reservedSize; public IntPtr reservedPtr,input,output,error;
    }
    [StructLayout(LayoutKind.Sequential)] struct PROCESS_INFORMATION { public IntPtr process,thread; public uint pid,tid; }
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcessW(string app,StringBuilder command,IntPtr p,IntPtr t,bool inherit,uint flags,IntPtr environment,string cwd,ref STARTUPINFO startup,out PROCESS_INFORMATION info);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr process,uint millis);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr process,out uint code);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr process,uint code);
    static string Modes(out bool valid) {
        StringBuilder text=new StringBuilder("{"); valid=true;
        for(int index=0;index<3;index++) {
            uint value; bool ok=GetConsoleMode(GetStdHandle(-10-index),out value);
            if(index<2) valid=valid&&ok;
            if(index!=0) text.Append(',');
            text.Append('"').Append(index).Append("\":{\"available\":").Append(ok?"true":"false")
                .Append(",\"mode\":").Append(ok?value:0).Append(",\"error\":").Append(ok?0:Marshal.GetLastWin32Error()).Append('}');
        }
        return text.Append('}').ToString();
    }
    public static int Main(string[] args) {
        if(args.Length!=3) return 125;
        // These devices refer only to the already attached private ConPTY.
        // Read access is required even on output handles for GetConsoleMode.
        IntPtr oldInput=GetStdHandle(-10),oldOutput=GetStdHandle(-11),oldError=GetStdHandle(-12);
        IntPtr input=CreateFileW("CONIN$",0xC0000000,3,IntPtr.Zero,3,0,IntPtr.Zero);
        IntPtr output=CreateFileW("CONOUT$",0xC0000000,3,IntPtr.Zero,3,0,IntPtr.Zero);
        if(input==new IntPtr(-1) || output==new IntPtr(-1)) return 125;
        if(!SetHandleInformation(input,1,1) || !SetHandleInformation(output,1,1)) return 125;
        SetStdHandle(-10,input); SetStdHandle(-11,output); SetStdHandle(-12,output);
        bool beforeValid,afterValid;
        uint inputMode,outputMode;
        GetConsoleMode(input,out inputMode); GetConsoleMode(output,out outputMode);
        string before=Modes(out beforeValid);
        File.WriteAllText(args[2],"{\"before\":"+before+",\"before_valid\":"+(beforeValid?"true":"false")+"}",Encoding.ASCII);
        int status=125;
        try {
            if(!beforeValid) return 125;
            STARTUPINFO startup=new STARTUPINFO(); startup.cb=Marshal.SizeOf(typeof(STARTUPINFO));
            startup.flags=0x00000100; startup.input=input; startup.output=output; startup.error=output;
            PROCESS_INFORMATION child;
            if(!CreateProcessW(args[0],new StringBuilder("\""+args[0]+"\" "+args[1]),IntPtr.Zero,IntPtr.Zero,true,0,IntPtr.Zero,Path.GetDirectoryName(args[0]),ref startup,out child)) return 125;
            try {
                uint wait=WaitForSingleObject(child.process,10000);
                if(wait==258) { TerminateProcess(child.process,137); WaitForSingleObject(child.process,2000); }
                uint code; if(!GetExitCodeProcess(child.process,out code)) return 125;
                status=unchecked((int)code);
            } finally { CloseHandle(child.thread); CloseHandle(child.process); }
            return status;
        } finally {
            string afterProgram=Modes(out afterValid);
            // Restore only this private pseudoconsole, retaining the program's
            // unmodified after-state separately from the harness restoration.
            bool restored=SetConsoleMode(input,inputMode) && SetConsoleMode(output,outputMode);
            string after=Modes(out afterValid);
            restored=restored && before==after;
            File.WriteAllText(args[2],"{\"before\":"+before+",\"after_program\":"+afterProgram+",\"program_same\":"+(before==afterProgram?"true":"false")+",\"restored\":"+(restored?"true":"false")+",\"after\":"+after+",\"before_valid\":"+(beforeValid?"true":"false")+
                ",\"after_valid\":"+(afterValid?"true":"false")+",\"same\":"+(before==after?"true":"false")+",\"status\":"+status+"}",Encoding.ASCII);
            SetStdHandle(-10,oldInput); SetStdHandle(-11,oldOutput); SetStdHandle(-12,oldError);
            CloseHandle(input); CloseHandle(output);
        }
    }
}
