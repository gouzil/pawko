"""Drive only the disposable Unix-domain builder, never an IP endpoint."""
import json, socket, sys, time
from pathlib import Path
job=Path(sys.argv[1]); mode=sys.argv[2]; path=str(job/'builder.sock')
def exchange(message):
    with socket.socket(socket.AF_UNIX,socket.SOCK_STREAM) as client:
        client.settimeout(120); client.connect(path); client.sendall(json.dumps(message).encode()+b'\n')
        data=b''
        while not data.endswith(b'\n'):
            part=client.recv(4096)
            if not part: raise RuntimeError('builder response ended')
            data+=part
        return json.loads(data)
if mode=='ready':
    end=time.monotonic()+15
    while True:
        try:
            assert exchange({'op':'health'})=={'ready':True}; print('BUILDER_REACHABLE'); break
        except OSError:
            if time.monotonic()>end: raise
            time.sleep(.05)
elif mode=='unavailable':
    try: exchange({'op':'health'})
    except OSError as e: print('BUILDER_UNAVAILABLE errno='+str(e.errno))
    else: raise AssertionError('stopped builder was reachable')
elif mode=='build-unknown':
    claimed=json.loads((job/'model-request.json').read_text())
    try: exchange({'op':'build','id':'offline-revision','base_sha256':claimed['base']['sha256']})
    except RuntimeError as e:
        assert str(e)=='builder response ended'; print('BUILDER_RESPONSE_UNKNOWN no success receipt')
    else: raise AssertionError('unexpected success receipt')
elif mode=='build':
    claimed=json.loads((job/'model-request.json').read_text())
    assert exchange({'op':'build','id':'offline-revision','base_sha256':claimed['base']['sha256']})=={'built':True}
    print('BUILDER_RESPONSE built once')
else: raise ValueError('unknown mode')
