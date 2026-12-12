#!/usr/bin/env python3
"""Persisted pinned CLI open_slots dict differential; test-only C oracle."""
import argparse, ctypes, hashlib, io, json, pathlib, random, shutil, struct
import subprocess, sys, tarfile, tempfile

PIN = '666220065b7cd5073fde6d176dbd278b510c263c'
ARCHIVE_SHA = '0f4ede7f601a710922953c209506a7887ca371ced917b0553ffb5695ab01762f'
INPUT_SHA = 'e9d619ea4c289360e6592ed67879ce12f720bda97159d385b69982e01e76de2f'
MODULE_SHA = '2ba25931abb3394003006685783a4f21d7e5d0e18d0d3118c9897f870db6e208'
parser = argparse.ArgumentParser(description=__doc__)
source = parser.add_mutually_exclusive_group()
source.add_argument('--source', type=pathlib.Path, default=None,
                    help='pinned git checkout (default /root/code/redis; read-only git archive)')
source.add_argument('--source-archive', type=pathlib.Path,
                    help='exact git archive --format=tar PIN src; SHA verified')
parser.add_argument('--module', type=pathlib.Path,
                    default=pathlib.Path(__file__).resolve().parents[1]/'src/cluster_dict.rs')
parser.add_argument('--output-dir', required=True, type=pathlib.Path,
                    help='parent for a fresh isolated run directory; never overwritten')
parser.add_argument('--smoke', action='store_true', help='run four existing cases only')
parser.add_argument('--cc', default='cc')
parser.add_argument('--rustc', default='rustc')
args = parser.parse_args()
assert sys.byteorder == 'little' and struct.calcsize('P') == 8, 'pinned 64-bit little-endian oracle only'
args.output_dir.mkdir(parents=True, exist_ok=True)
root = pathlib.Path(tempfile.mkdtemp(prefix='run-', dir=args.output_dir.resolve()))
print('ARTIFACTS', root, flush=True)
commands = []
def run(command):
    commands.append([str(x) for x in command])
    result = subprocess.run(command, capture_output=True, timeout=60)
    with (root/'build.log').open('ab') as log:
        log.write((repr(commands[-1])+'\n').encode()+result.stdout+result.stderr)
    result.check_returncode()
    return result.stdout
archive = (args.source_archive.read_bytes() if args.source_archive else
           run(['git', '-C', str(args.source or '/root/code/redis'), 'archive',
                '--format=tar', PIN, 'src']))
assert hashlib.sha256(archive).hexdigest() == ARCHIVE_SHA, 'unverified source archive'
(root/'source.tar').write_bytes(archive)
with tarfile.open(fileobj=io.BytesIO(archive), mode='r:') as tar:
    tar.extractall(root/'source', filter='data')
src = root/'source/src'
for path in sorted((root/'source').rglob('*'), reverse=True):
    if not path.is_symlink():
        path.chmod(0o555 if path.is_dir() else 0o444)
(root/'source.tar').chmod(0o444)
support = pathlib.Path(__file__).resolve().parent/'cluster-dict-support'
for name in ['oracle.c', 'candidate.rs']:
    shutil.copyfile(support/name, root/name)
shutil.copyfile(args.module, root/'cluster_dict.rs')
(root/'cluster_dict.rs').chmod(0o444)
module_sha = hashlib.sha256((root/'cluster_dict.rs').read_bytes()).hexdigest()
# Record helper identity; allow an explicitly supplied later candidate for regression use.
for name in ['dict', 'siphash', 'sds', 'zmalloc']:
    run([args.cc, '-std=gnu11', '-O2', '-ffunction-sections', '-fdata-sections',
         '-I'+str(src), '-c', str(src/(name+'.c')), '-o', str(root/(name+'.o'))])
run([args.cc, '-std=gnu11', '-O2', '-ffunction-sections', '-fdata-sections',
     '-I'+str(src), str(root/'oracle.c'),
     *[str(root/(name+'.o')) for name in ['dict', 'siphash', 'sds', 'zmalloc']],
     '-Wl,--gc-sections', '-o', str(root/'oracle')])
run([args.cc, '-std=gnu11', '-O2', '-shared', '-fPIC', str(src/'siphash.c'),
     '-o', str(root/'siphash.so')])
run([args.rustc, '--edition=2024', '-O', str(root/'candidate.rs'),
     '-o', str(root/'candidate')])
manifest = {'source_commit': PIN, 'source_archive_sha256': ARCHIVE_SHA,
            'module_sha256': module_sha, 'original_module_sha256': MODULE_SHA,
            'smoke': args.smoke, 'commands': commands,
            'python': sys.version,
            'cc_version': run([args.cc, '--version']).decode(),
            'rustc_version': run([args.rustc, '--version']).decode(),
            'files_sha256': {p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                for p in [root/'oracle.c', root/'candidate.rs', root/'oracle',
                          root/'candidate', root/'siphash.so']}}
(root/'manifest.json').write_text(json.dumps(manifest, indent=2))

rng=random.Random(666220065);cases=[]
def add(name,keys):cases.append((name,keys))
for n in list(range(0,70))+[111,112,113,114,223,224,225,447,448,449,895,896,897,1791,1792,1793,4096,16384,65536]:
 v=[str(i).encode() for i in range(n)]
 for label,keys in [('forward',v),('reverse',v[::-1]),('mixed',rng.sample(v,len(v)))]:add(f'boundary-{n}-{label}',keys)
 if n<2000:
  add(f'duplicate-boundary-{n}',v+[rng.choice(v) for _ in range(40)] if v else [])
  add(f'duplicates-interleaved-{n}',[k for x in v for k in [x,x]])
lib=ctypes.CDLL(str(root/'siphash.so'));lib.siphash.argtypes=[ctypes.c_void_p,ctypes.c_size_t,ctypes.c_void_p];lib.siphash.restype=ctypes.c_uint64
def h(k):return lib.siphash(k,len(k),bytes(16))
coll=[str(i).encode() for i in range(100000) if h(str(i).encode())&255==0]
for n in [7,8,9,14,15,16,28,29,30,56,57,58,112,113,200,len(coll)]:
 for label,keys in [('forward',coll[:n]),('reverse',coll[:n][::-1]),('mixed',rng.sample(coll[:n],n))]:add(f'collision-{n}-{label}',keys)
for i in range(2500):
 n=rng.randrange(0,500)
 pool=[rng.randbytes(rng.randrange(0,65)) for _ in range(rng.randrange(1,200))]
 add(f'binary-duplicates-{i}',[rng.choice(pool) for _ in range(n)])
for i in range(1500):
 n=rng.randrange(1,1500)
 pool=[str(rng.randrange(20000)).encode().rjust(rng.randrange(1,8),b'0') for _ in range(n)]
 rng.shuffle(pool);add(f'raw-slots-{i}',pool)

def encode_cases(values):
 return b''.join(struct.pack('<I',len(keys))+b''.join(struct.pack('<I',len(k))+k for k in keys) for _,keys in values)
full_data=encode_cases(cases)
assert len(cases)==4487 and len(coll)==378
assert hashlib.sha256(full_data).hexdigest()==INPUT_SHA, 'original corpus changed'
(root/'corpus.json').write_text(json.dumps({'count':len(cases),'input_sha256':INPUT_SHA,'seed':666220065,'forced_collision_keys':len(coll)},indent=2))
if args.smoke:
 names={'boundary-7-forward','boundary-15-forward','duplicate-boundary-7','binary-duplicates-0'}
 cases=[case for case in cases if case[0] in names]
 assert len(cases)==4
 data=encode_cases(cases)
else:
 data=full_data
(root/'input.frames').write_bytes(data)

outputs={}
for role,path in [('source',str(root/'oracle')),('candidate',str(root/'candidate'))]:
 r=subprocess.run([path],input=data,capture_output=True,timeout=40);r.check_returncode();assert not r.stderr
 (root/(role+'.frames')).write_bytes(r.stdout);outputs[role]=r.stdout
 if role=='source':
  repeat=subprocess.run([path],input=data,capture_output=True,timeout=40);repeat.check_returncode();assert repeat.stdout==r.stdout
def frames(raw):
 p=0
 for _,keys in cases:
  n=struct.unpack_from('<I',raw,p)[0];p+=4;values=[]
  for _ in range(n):l=struct.unpack_from('<I',raw,p)[0];p+=4;values.append(raw[p:p+l]);p+=l
  yield values
 assert p==len(raw)
rows=[]
for (name,keys),a,b in zip(cases,frames(outputs['source']),frames(outputs['candidate'])):
 valid=a==b;rows.append({'case':name,'keys':len(keys),'unique':len(set(keys)),'passed':valid})
 if not valid:print('FAIL',name,repr(a[:35]),repr(b[:35]));break
(root/'summary.json').write_text(json.dumps({'cases':rows,'count':len(cases),'all_compared':len(rows)==len(cases),'exact_frames_equal':outputs['source']==outputs['candidate'],'source_repeat_equal':True,'input_sha256':hashlib.sha256(data).hexdigest(),'forced_collision_keys':len(coll)},indent=2))
print('RESULT',len(rows),len(cases),outputs['source']==outputs['candidate'],'collisionkeys',len(coll))
assert len(rows)==len(cases) and all(r['passed'] for r in rows)
