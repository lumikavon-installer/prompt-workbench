"""CLI parser/error boundary acceptance. Intentionally never connects to a socket."""
import json, pathlib, subprocess, tempfile
root=pathlib.Path(__file__).resolve().parents[2]
cli=root/'target/debug/promptctl'
cases=[(['--help'],None,0),(['--version'],None,0),(['--timeout','0','info'],None,2),(['delete','sample','--revision','1'],None,2),(['create','-'],'not json',2),(['create','-'],'[]',2),(['rpc','bad-method'],None,2),(['create','-'],'x'*(1024*1024+1),2)]
for args,data,expected in cases:
    # 'create []' validates params before transport; rpc malformed method likewise.
    p=subprocess.run([str(cli),*args],input=data,text=True,encoding="utf-8",capture_output=True,timeout=10)
    assert p.returncode==expected,(args,p.returncode,p.stdout,p.stderr)
    if args[0] not in ['--help','--version','--timeout']:
        v=json.loads(p.stderr)
        code=v['error']['code']
        expected_code={'delete':'CONFIRMATION_REQUIRED','rpc':'INVALID_REQUEST'}.get(args[0])
        if args[0]=='create': expected_code='INVALID_JSON' if data=='not json' else 'INVALID_PARAMS' if data=='[]' else 'FRAME_TOO_LARGE'
        assert code==expected_code,(args,code,expected_code)
    print('PASS', ' '.join(args))
print(f'{len(cases)} CLI parser/error cases passed; no service or socket call attempted.')
