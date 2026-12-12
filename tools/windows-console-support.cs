// Test-only owned ConPTY supervisor. No production CLI implementation.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class OwnedConsoleSmoke {
    [StructLayout(LayoutKind.Sequential)] struct COORD { public short X, Y; }
    [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct STARTUPINFO {
        public int cb; public string reserved, desktop, title;
        public int x,y,xSize,ySize,xChars,yChars,fill,flags;
        public short show,reservedSize; public IntPtr reservedPtr,input,output,error;
    }
    [StructLayout(LayoutKind.Sequential)] struct STARTUPINFOEX { public STARTUPINFO startup; public IntPtr attributes; }
    [StructLayout(LayoutKind.Sequential)] struct PROCESS_INFORMATION { public IntPtr process,thread; public uint pid,tid; }
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool CreatePipe(out IntPtr read,out IntPtr write,IntPtr security,uint size);
    [DllImport("kernel32.dll")] static extern int CreatePseudoConsole(COORD size,IntPtr input,IntPtr output,uint flags,out IntPtr console);
    [DllImport("kernel32.dll")] static extern void ClosePseudoConsole(IntPtr console);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool ReadFile(IntPtr file,byte[] buffer,int size,out int read,IntPtr overlapped);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool WriteFile(IntPtr file,byte[] buffer,int size,out int written,IntPtr overlapped);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool InitializeProcThreadAttributeList(IntPtr list,int count,int flags,ref IntPtr size);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool UpdateProcThreadAttribute(IntPtr list,uint flags,IntPtr attribute,IntPtr value,IntPtr size,IntPtr previous,IntPtr returned);
    [DllImport("kernel32.dll")] static extern void DeleteProcThreadAttributeList(IntPtr list);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcessW(string app,StringBuilder command,IntPtr processSecurity,IntPtr threadSecurity,bool inherit,uint flags,IntPtr environment,string cwd,ref STARTUPINFOEX startup,out PROCESS_INFORMATION process);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr handle,uint millis);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool GetExitCodeProcess(IntPtr handle,out uint status);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool TerminateProcess(IntPtr handle,uint status);
    [DllImport("kernel32.dll")] static extern IntPtr GetStdHandle(int which);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool GetConsoleMode(IntPtr handle,out uint mode);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern IntPtr GetModuleHandle(string name);
    [DllImport("kernel32.dll", CharSet=CharSet.Ansi)] static extern IntPtr GetProcAddress(IntPtr module,string name);

    [StructLayout(LayoutKind.Sequential)] struct BASIC_LIMITS {
        public long processTime,jobTime; public uint flags;
        public UIntPtr minimumWorkingSet,maximumWorkingSet; public uint activeProcesses;
        public UIntPtr affinity; public uint priority,scheduling;
    }
    [StructLayout(LayoutKind.Sequential)] struct IO_COUNTERS { public ulong readOperations,writeOperations,otherOperations,readBytes,writeBytes,otherBytes; }
    [StructLayout(LayoutKind.Sequential)] struct EXTENDED_LIMITS {
        public BASIC_LIMITS basic; public IO_COUNTERS io;
        public UIntPtr processMemory,jobMemory,peakProcessMemory,peakJobMemory;
    }
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr CreateJobObjectW(IntPtr security,string name);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool SetInformationJobObject(IntPtr job,int kind,ref EXTENDED_LIMITS limits,int size);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool AssignProcessToJobObject(IntPtr job,IntPtr process);
    [DllImport("kernel32.dll",SetLastError=true)] static extern uint ResumeThread(IntPtr thread);

    public sealed class Mode { public int Stream; public bool Available; public uint Value; public int Error; }
    public sealed class ConsoleResult {
        public string Error, InputHex, RawHex, ReadError, ChildConsoleReceipt;
        public bool Capability, TimedOut, ExitObserved, InputWritten, PromptObserved, OutputGateObserved;
        public bool ReaderStopped, ConsoleClosed, HandlesClosed, ParentModesUnchanged, OwnedJobAssigned, AfterInputWritten, FollowingPromptObserved;
        public long OutputGateObservedMillis, AfterInputWrittenMillis, FollowingPromptObservedMillis;
        public int PongRawOffset=-1, FollowingPromptRawOffset=-1;
        public uint ProcessId, ExitCode;
        public long ElapsedMillis;
        public Mode[] ParentModesBefore, ParentModesAfter;
    }
    public static string Hex(byte[] data) { return BitConverter.ToString(data).Replace("-", "").ToLowerInvariant(); }
    static Mode[] Modes() {
        List<Mode> result=new List<Mode>();
        for(int which=-10;which>=-12;which--) {
            uint value; bool ok=GetConsoleMode(GetStdHandle(which),out value);
            result.Add(new Mode { Stream=which,Available=ok,Value=ok?value:0,Error=ok?0:Marshal.GetLastWin32Error() });
        }
        return result.ToArray();
    }
    static bool EqualModes(Mode[] a,Mode[] b) {
        for(int i=0;i<a.Length;i++) if(a[i].Available!=b[i].Available || a[i].Value!=b[i].Value || a[i].Error!=b[i].Error) return false;
        return true;
    }
    static void Check(bool ok,string message) { if(!ok) throw new IOException(message+" Win32="+Marshal.GetLastWin32Error()); }
    static IntPtr ChildEnvironment(string artifactRoot) {
        SortedDictionary<string,string> values=new SortedDictionary<string,string>(StringComparer.OrdinalIgnoreCase);
        foreach(DictionaryEntry entry in Environment.GetEnvironmentVariables()) {
            string key=(string)entry.Key;
            if(key.StartsWith("REDISCLI_",StringComparison.OrdinalIgnoreCase) || key=="FAKETTY" || key=="FAKETTY_WITH_PROMPT" || key=="LD_PRELOAD") continue;
            values[key]=(string)entry.Value;
        }
        values["TERM"]="xterm";
        values["REDISCLI_HISTFILE"]=Path.Combine(artifactRoot,"owned.history");
        values["REDISCLI_RCFILE"]=Path.Combine(artifactRoot,"owned.rc");
        StringBuilder block=new StringBuilder();
        foreach(KeyValuePair<string,string> item in values) block.Append(item.Key).Append('=').Append(item.Value).Append('\0');
        block.Append('\0');
        return Marshal.StringToHGlobalUni(block.ToString());
    }
    static void Close(ref IntPtr handle,ref bool success) {
        if(handle!=IntPtr.Zero) { success=CloseHandle(handle)&&success; handle=IntPtr.Zero; }
    }
    public static ConsoleResult Run(string executable,string arguments,byte[] input,int deadlineMillis,bool waitPrompt,string pidReceipt,string outputGate,byte[] afterInput,string childWrapper) {
        return RunCore(executable,arguments,input,deadlineMillis,waitPrompt,pidReceipt,outputGate,afterInput,childWrapper,null);
    }
    public static ConsoleResult RunKeyCase(string executable,string arguments,byte[] input,int deadlineMillis,bool waitPrompt,string pidReceipt,string outputGate,byte[] afterInput,string childWrapper,string followingPrompt) {
        return RunCore(executable,arguments,input,deadlineMillis,waitPrompt,pidReceipt,outputGate,afterInput,childWrapper,followingPrompt);
    }
    static int FindBytes(byte[] data,byte[] token,int start) {
        for(int i=start;i<=data.Length-token.Length;i++) {
            int j=0; while(j<token.Length && data[i+j]==token[j]) j++;
            if(j==token.Length) return i;
        }
        return -1;
    }
    static ConsoleResult RunCore(string executable,string arguments,byte[] input,int deadlineMillis,bool waitPrompt,string pidReceipt,string outputGate,byte[] afterInput,string childWrapper,string followingPrompt) {
        ConsoleResult result=new ConsoleResult();
        result.ParentModesBefore=Modes(); result.InputHex=Hex(input)+(afterInput==null?"":Hex(afterInput)); result.Error=""; result.ReadError="";
        Stopwatch clock=Stopwatch.StartNew();
        IntPtr inputRead=IntPtr.Zero,inputWrite=IntPtr.Zero,outputRead=IntPtr.Zero,outputWrite=IntPtr.Zero;
        IntPtr console=IntPtr.Zero,attributes=IntPtr.Zero,environment=IntPtr.Zero,job=IntPtr.Zero;
        PROCESS_INFORMATION process=new PROCESS_INFORMATION();
        bool attributesInitialized=false, handlesOK=true;
        MemoryStream transcript=new MemoryStream(); object sync=new object(); Thread reader=null;
        try {
            result.Capability=GetProcAddress(GetModuleHandle("kernel32.dll"),"CreatePseudoConsole")!=IntPtr.Zero;
            if(!result.Capability) throw new PlatformNotSupportedException("CreatePseudoConsole export unavailable");
            Check(CreatePipe(out inputRead,out inputWrite,IntPtr.Zero,0),"CreatePipe input");
            Check(CreatePipe(out outputRead,out outputWrite,IntPtr.Zero,0),"CreatePipe output");
            COORD size=new COORD { X=80,Y=24 };
            int hr=CreatePseudoConsole(size,inputRead,outputWrite,0,out console);
            if(hr!=0) throw new IOException("CreatePseudoConsole HRESULT="+hr);
            Close(ref inputRead,ref handlesOK); Close(ref outputWrite,ref handlesOK);
            IntPtr readerHandle=outputRead;
            reader=new Thread(delegate() {
                byte[] buffer=new byte[8192]; int count;
                while(ReadFile(readerHandle,buffer,buffer.Length,out count,IntPtr.Zero)) {
                    if(count==0) break;
                    lock(sync) transcript.Write(buffer,0,count);
                }
                int error=Marshal.GetLastWin32Error();
                if(error!=0 && error!=109 && error!=6 && error!=995) result.ReadError="ReadFile Win32="+error;
            });
            reader.IsBackground=true; reader.Start();
            IntPtr bytes=IntPtr.Zero;
            InitializeProcThreadAttributeList(IntPtr.Zero,1,0,ref bytes);
            attributes=Marshal.AllocHGlobal(bytes);
            Check(InitializeProcThreadAttributeList(attributes,1,0,ref bytes),"InitializeProcThreadAttributeList");
            attributesInitialized=true;
            Check(UpdateProcThreadAttribute(attributes,0,new IntPtr(0x00020016),console,new IntPtr(IntPtr.Size),IntPtr.Zero,IntPtr.Zero),"UpdateProcThreadAttribute PSEUDOCONSOLE");
            STARTUPINFOEX startup=new STARTUPINFOEX(); startup.startup.cb=Marshal.SizeOf(typeof(STARTUPINFOEX)); startup.attributes=attributes;
            environment=ChildEnvironment(Path.GetDirectoryName(pidReceipt));
            job=CreateJobObjectW(IntPtr.Zero,null);
            Check(job!=IntPtr.Zero,"Create owned job");
            EXTENDED_LIMITS limits=new EXTENDED_LIMITS(); limits.basic.flags=0x00002000;
            Check(SetInformationJobObject(job,9,ref limits,Marshal.SizeOf(typeof(EXTENDED_LIMITS))),"Set kill-on-close job");
            // Explicit test-only console-device handles avoid inheriting WSL's
            // redirected stdio even though the process is attached to ConPTY.
            string launcher=Environment.GetEnvironmentVariable("ComSpec");
            string inner="\""+childWrapper+"\" \""+executable+"\" \""+arguments+"\" \""+pidReceipt+".console.json\" <CONIN$ >CONOUT$ 2>&1";
            string launchArguments="/D /S /C \""+inner+"\"";
            Check(CreateProcessW(launcher,new StringBuilder("\""+launcher+"\" "+launchArguments),IntPtr.Zero,IntPtr.Zero,false,0x00080000|0x00000400|0x00000004,environment,Path.GetDirectoryName(executable),ref startup,out process),"CreateProcessW owned launcher");
            Check(AssignProcessToJobObject(job,process.process),"Assign owned launcher job");
            result.OwnedJobAssigned=true;
            Check(ResumeThread(process.thread)!=UInt32.MaxValue,"Resume owned launcher");
            result.ProcessId=process.pid;
            File.WriteAllText(pidReceipt,process.pid.ToString(),Encoding.ASCII);
            if(waitPrompt) {
                while(clock.ElapsedMilliseconds<Math.Min(deadlineMillis,2000)) {
                    byte[] current; lock(sync) current=transcript.ToArray();
                    if(Encoding.ASCII.GetString(current).Contains(outputGate==null?"> ":">")) { result.PromptObserved=true; break; }
                    if(WaitForSingleObject(process.process,0)==0) break;
                    Thread.Sleep(10);
                }
            }
            if(!waitPrompt || result.PromptObserved) {
                int written;
                Check(WriteFile(inputWrite,input,input.Length,out written,IntPtr.Zero) && written==input.Length,"WriteFile input");
                result.InputWritten=true;
                if(outputGate!=null) {
                    string gateHex=Hex(Encoding.ASCII.GetBytes(outputGate));
                    while(clock.ElapsedMilliseconds<Math.Min(deadlineMillis,3000)) {
                        byte[] current; lock(sync) current=transcript.ToArray();
                        if(followingPrompt==null) {
                            if(Hex(current).Contains(gateHex)) { result.OutputGateObserved=true; result.OutputGateObservedMillis=clock.ElapsedMilliseconds; break; }
                        } else {
                            byte[] gateBytes=Encoding.ASCII.GetBytes(outputGate);
                            int pong=FindBytes(current,gateBytes,0);
                            if(pong>=0) {
                                if(!result.OutputGateObserved) {
                                    result.OutputGateObserved=true; result.OutputGateObservedMillis=clock.ElapsedMilliseconds; result.PongRawOffset=pong;
                                }
                                int prompt=FindBytes(current,Encoding.ASCII.GetBytes(followingPrompt),pong+gateBytes.Length);
                                if(prompt>=0) {
                                    result.FollowingPromptObserved=true; result.FollowingPromptObservedMillis=clock.ElapsedMilliseconds;
                                    result.FollowingPromptRawOffset=prompt; break;
                                }
                            }
                        }
                        if(WaitForSingleObject(process.process,0)==0) break;
                        Thread.Sleep(10);
                    }
                    if(!result.OutputGateObserved) throw new IOException("capability output sentinel deadline");
                    if(followingPrompt!=null && !result.FollowingPromptObserved) throw new IOException("following prompt after PONG deadline");
                    if(afterInput!=null) {
                        Check(WriteFile(inputWrite,afterInput,afterInput.Length,out written,IntPtr.Zero) && written==afterInput.Length,"WriteFile staged exit");
                        result.AfterInputWritten=true; result.AfterInputWrittenMillis=clock.ElapsedMilliseconds;
                    }
                }
            }
            uint remaining=(uint)Math.Max(1,deadlineMillis-clock.ElapsedMilliseconds);
            uint wait=WaitForSingleObject(process.process,remaining);
            if(wait==258) { result.TimedOut=true; Check(TerminateProcess(process.process,137),"Terminate owned child"); wait=WaitForSingleObject(process.process,2000); }
            result.ExitObserved=wait==0;
            uint exit; if(result.ExitObserved && GetExitCodeProcess(process.process,out exit)) result.ExitCode=exit;
            else throw new IOException("No owned child exit status, wait="+wait);
        } catch(Exception error) { result.Error=error.ToString(); }
        finally {
            if(process.process!=IntPtr.Zero && WaitForSingleObject(process.process,0)!=0) {
                TerminateProcess(process.process,137); WaitForSingleObject(process.process,2000);
            }
            Close(ref job,ref handlesOK);
            Close(ref inputWrite,ref handlesOK);
            if(console!=IntPtr.Zero) {
                IntPtr ownedConsole=console; console=IntPtr.Zero;
                Thread closer=new Thread(delegate() { ClosePseudoConsole(ownedConsole); result.ConsoleClosed=true; });
                closer.IsBackground=true; closer.Start();
                if(!closer.Join(3000)) { result.Error+=" ClosePseudoConsole deadline"; handlesOK=false; }
            }
            if(reader!=null) {
                result.ReaderStopped=reader.Join(3000);
                if(!result.ReaderStopped) { result.Error+=" output reader deadline"; handlesOK=false; }
            }
            Close(ref inputRead,ref handlesOK); Close(ref outputRead,ref handlesOK); Close(ref outputWrite,ref handlesOK);
            Close(ref process.thread,ref handlesOK); Close(ref process.process,ref handlesOK);
            if(attributesInitialized) DeleteProcThreadAttributeList(attributes);
            if(attributes!=IntPtr.Zero) Marshal.FreeHGlobal(attributes);
            if(environment!=IntPtr.Zero) Marshal.FreeHGlobal(environment);
            result.HandlesClosed=handlesOK;
            lock(sync) result.RawHex=Hex(transcript.ToArray());
            result.ParentModesAfter=Modes(); result.ParentModesUnchanged=EqualModes(result.ParentModesBefore,result.ParentModesAfter);
            if(File.Exists(pidReceipt+".console.json")) result.ChildConsoleReceipt=File.ReadAllText(pidReceipt+".console.json",Encoding.ASCII);
            result.ElapsedMillis=clock.ElapsedMilliseconds;
        }
        return result;
    }

    public sealed class Peer : IDisposable {
        TcpListener listener; Thread worker; volatile bool stop; public int Port;
        public List<string[]> CommandsHex=new List<string[]>(); public List<string> ResponsesHex=new List<string>(); public List<string> Errors=new List<string>();
        public string RawHex=""; public bool WorkerStopped;
        MemoryStream raw=new MemoryStream(); object sync=new object();
        public Peer() {
            listener=new TcpListener(IPAddress.Loopback,0); listener.Start(1);
            Port=((IPEndPoint)listener.LocalEndpoint).Port;
            worker=new Thread(Serve); worker.IsBackground=true; worker.Start();
        }
        byte[] ReadLine(Stream stream) {
            MemoryStream line=new MemoryStream(); int value;
            while((value=stream.ReadByte())!=-1) { raw.WriteByte((byte)value); line.WriteByte((byte)value); if(value==10) return line.ToArray(); if(line.Length>65536) throw new IOException("fixture line bound"); }
            if(line.Length!=0) throw new IOException("partial fixture line"); return null;
        }
        string LineText(byte[] line) { if(line==null || line.Length<2 || line[line.Length-2]!=13) throw new IOException("invalid fixture CRLF"); return Encoding.ASCII.GetString(line,0,line.Length-2); }
        void Serve() {
            try {
                while(!stop && !listener.Pending()) Thread.Sleep(10);
                if(stop) return;
                using(TcpClient client=listener.AcceptTcpClient()) {
                    client.ReceiveTimeout=2000; client.SendTimeout=2000;
                    using(NetworkStream stream=client.GetStream()) while(!stop) {
                        byte[] first=ReadLine(stream); if(first==null) break;
                        string header=LineText(first); if(!header.StartsWith("*")) throw new IOException("expected RESP array");
                        int n=Int32.Parse(header.Substring(1)); if(n<0 || n>64) throw new IOException("fixture argc bound");
                        List<byte[]> args=new List<byte[]>();
                        for(int i=0;i<n;i++) {
                            string length=LineText(ReadLine(stream)); if(!length.StartsWith("$")) throw new IOException("expected bulk");
                            int size=Int32.Parse(length.Substring(1)); if(size<0 || size>65536) throw new IOException("fixture bulk bound");
                            byte[] value=new byte[size]; int offset=0;
                            while(offset<size) { int count=stream.Read(value,offset,size-offset); if(count==0) throw new IOException("partial bulk"); raw.Write(value,offset,count); offset+=count; }
                            int cr=stream.ReadByte(),lf=stream.ReadByte(); if(cr>=0) raw.WriteByte((byte)cr); if(lf>=0) raw.WriteByte((byte)lf);
                            if(cr!=13 || lf!=10) throw new IOException("bulk terminator"); args.Add(value);
                        }
                        string[] hex=new string[args.Count]; for(int i=0;i<args.Count;i++) hex[i]=Hex(args[i]);
                        lock(sync) CommandsHex.Add(hex);
                        string response;
                        if(args.Count==2 && Encoding.ASCII.GetString(args[0]).ToUpperInvariant()=="COMMAND" && Encoding.ASCII.GetString(args[1]).ToUpperInvariant()=="DOCS") response="%0\r\n";
                        else if(args.Count==1 && Encoding.ASCII.GetString(args[0]).ToUpperInvariant()=="PING") response="+PONG\r\n";
                        else { lock(sync) Errors.Add("unexpected actual command "+String.Join(",",hex)); response="-ERR unexpected fixture command\r\n"; }
                        byte[] output=Encoding.ASCII.GetBytes(response); stream.Write(output,0,output.Length);
                        lock(sync) ResponsesHex.Add(Hex(output));
                    }
                }
            } catch(Exception error) { if(!stop) lock(sync) Errors.Add(error.ToString()); }
        }
        public void Dispose() {
            stop=true; listener.Stop(); WorkerStopped=worker.Join(3000);
            if(!WorkerStopped) Errors.Add("owned peer deadline");
            RawHex=Hex(raw.ToArray());
        }
    }
}
