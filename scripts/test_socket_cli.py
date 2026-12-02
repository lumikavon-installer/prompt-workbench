#!/usr/bin/env python3
"""Opt-in real CLI↔AF_UNIX service test. Run only where AF_UNIX is permitted.
Not executed in the restricted build environment; no TCP or fake fallback.
"""
import argparse,json,os,pathlib,subprocess,tempfile,time
p=argparse.ArgumentParser();p.add_argument('--cli',required=True);args=p.parse_args();cli=str(pathlib.Path(args.cli).resolve())
with tempfile.TemporaryDirectory(prefix='pwb-') as d:
 os.chmod(d,0o700)
 def cmd(*parts,payload=None,expected=0):
  x=subprocess.run([cli,'--data-dir',d,*parts],input=None if payload is None else json.dumps(payload),text=True,encoding="utf-8",capture_output=True,timeout=15)
  assert x.returncode==expected,(parts,x.returncode,x.stderr)
  return json.loads(x.stdout or x.stderr)
 service=subprocess.Popen([cli,'--data-dir',d,'serve'],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,encoding="utf-8")
 try:
  deadline=time.monotonic()+10
  while not pathlib.Path(d,'prompt.sock').exists():
   if service.poll() is not None: raise RuntimeError('Service failed: '+service.stderr.read())
   if time.monotonic()>deadline: raise TimeoutError('AF_UNIX service did not become ready')
   time.sleep(.05)
  a=cmd('create','-',payload={'title':'Socket acceptance','body':'Hello {{name}}','scene':'text'})['result'];ident=a['id']
  assert cmd('get',ident)['result']['body']=='Hello {{name}}'
  result=cmd('rpc','render','--params','-',payload={'id':ident,'variables':{'name':'世界'}})['result']
  assert result['text']=='Hello 世界'
  cmd('update','-',payload={'id':ident,'revision':1,'body':'Changed'})
  stale=cmd('update','-',payload={'id':ident,'revision':1,'body':'Stale'},expected=3)
  assert stale['error']['code']=='conflict'
  cmd('archive',ident,'--revision','2')
  assert cmd('search','--archived')['result']['total']==1
  cmd('restore',ident,'--revision','3')
  cmd('delete',ident,'--revision','4','--confirm')
  assert cmd('search')['result']['total']==0
  print('PASS: real standalone service and independent CLI data flow')
 finally:
  service.terminate()
  try: service.wait(timeout=5)
  except subprocess.TimeoutExpired: service.kill();service.wait()
