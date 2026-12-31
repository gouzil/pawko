"""Synthetic process-interruption probe; not a production recovery implementation."""
import fcntl, hashlib, json, os, sqlite3, struct, subprocess, sys, tempfile, unittest
from pathlib import Path
from versions import Versions
from test_version_handoff import HASHES

APP='com.example.pawko.splitfixture'
FIX=Path(os.environ['PAWKO_SPLIT_FIXTURE']) if os.environ.get('PAWKO_SPLIT_FIXTURE') else None
PROBE=os.environ.get('PAWKO_TRUST_PROBE')
VERIFY=os.environ.get('PAWKO_TEST_VERIFIER')

def probe(mode, directory, package, cap):
    return subprocess.run([PROBE, mode, str(directory), str(FIX/'root.pub'), str(package), APP, json.dumps(cap)],capture_output=True,text=True)

def store(db, cap, allow=True):
    root=(FIX/'root.pub').read_text()
    allowed={HASHES['1.nshpkg'],HASHES['2.nshpkg']}
    return Versions(db,'alice',VERIFY,root,'0.11.1',lambda *a:allow,
                    lambda u,a,r,p:u=='alice' and a==APP and hashlib.sha256(p).hexdigest() in allowed)

def child(db, directory, cap, phase, allow):
    # Test-only lock. Every participant in this probe takes it; it is not an OS identity proof.
    with open(str(directory)+'.lock','a') as lock:
        fcntl.flock(lock,fcntl.LOCK_EX)
        v=store(db,cap,allow)
        if not allow: raise PermissionError('simulated revoked')
        row=v.db.execute('SELECT package,identity,build FROM candidates WHERE user=? AND app=? AND request=?',('alice',APP,'two')).fetchone()
        if not row or hashlib.sha256(row[0]).hexdigest()!=HASHES['2.nshpkg'] or row[2]!=2:
            raise ValueError('candidate missing or mismatched')
        verified=v._verify(APP,row[0],cap)
        if (verified['identity'],verified['build'])!=(row[1],row[2]):raise ValueError('candidate identity mismatch')
        if phase=='before_trust':os._exit(71)
        result=probe('verify',directory,FIX/'2.nshpkg',cap)
        if result.returncode or result.stdout.split()!=[str(row[2]),row[1]]:raise ValueError('official trust mismatch')
        if probe('accept',directory,FIX/'2.nshpkg',cap).returncode:raise ValueError('trust accept failed')
        if phase=='after_trust':os._exit(72)
        v.enable(APP,'two',cap)
        if phase=='after_commit':os._exit(73)
        v.close()

@unittest.skipUnless(FIX and PROBE and VERIFY,'requires isolated test fixtures and compiled tools')
class TrustGapTest(unittest.TestCase):
    def test_crash_recovery_and_rejection(self):
        for filename,digest in HASHES.items(): self.assertEqual(hashlib.sha256((FIX/filename).read_bytes()).hexdigest(),digest)
        one=(FIX/'1.nshpkg').read_bytes(); two=(FIX/'2.nshpkg').read_bytes()
        length=struct.unpack_from('<I',one,8)[0];cap=json.loads(one[12:12+length])['capabilities']
        for phase,code in [('before_trust',71),('after_trust',72),('after_commit',73)]:
            with self.subTest(phase=phase), tempfile.TemporaryDirectory(prefix='pawko-trust-gap-') as d:
                root=Path(d);db=str(root/'state.sqlite');trust=root/'trust'
                v=store(db,cap);v.save(APP,'synthetic','v1',{'total':31000,'weights':[3,2,1]});v.enqueue(APP,'one')
                v.preview(APP,'one',one,cap);self.assertTrue(v.enable(APP,'one',cap))
                self.assertEqual(probe('init',trust,FIX/'1.nshpkg',cap).returncode,0)
                v.save(APP,'synthetic','v2',{'total':31000,'weights':[3,2,1]});v.enqueue(APP,'two');v.preview(APP,'two',two,cap);v.close()
                args=[sys.executable,__file__,'child',db,str(trust),json.dumps(cap),phase,'yes']
                p=subprocess.run(args,capture_output=True,text=True);self.assertEqual(p.returncode,code,p.stderr)
                v=store(db,cap);self.assertEqual(v.open(APP)[2],{'total':31000,'weights':[3,2,1]})
                self.assertEqual(v.db.execute('select count(*) from activations').fetchone()[0],2 if phase=='after_commit' else 1);v.close()
                self.assertEqual(probe('verify',trust,FIX/'1.nshpkg',cap).returncode==0,phase=='before_trust')
                args[-2]='none';args[-1]='no'
                self.assertNotEqual(subprocess.run(args,capture_output=True).returncode,0)
                v=store(db,cap);self.assertEqual(v.db.execute('select count(*) from activations').fetchone()[0],2 if phase=='after_commit' else 1);v.close()
                args[-1]='yes'
                v=store(db,cap)
                original=v.db.execute('select identity from candidates where user=? and app=? and request=?',('alice',APP,'two')).fetchone()[0]
                v.db.execute('update candidates set identity=? where user=? and app=? and request=?',('mismatch','alice',APP,'two'));v.db.commit();v.close()
                self.assertNotEqual(subprocess.run(args,capture_output=True).returncode,0)
                v=store(db,cap);self.assertEqual(v.db.execute('select count(*) from activations').fetchone()[0],2 if phase=='after_commit' else 1)
                v.db.execute('update candidates set identity=? where user=? and app=? and request=?',(original,'alice',APP,'two'));v.db.commit();v.close()
                missing=args.copy();missing[4]=str(root/'missing-trust')
                self.assertNotEqual(subprocess.run(missing,capture_output=True).returncode,0)
                self.assertFalse((root/'missing-trust').exists())
                incomplete=root/'incomplete-trust';incomplete.mkdir()
                (incomplete/'nsh-trust.json').write_bytes((trust/'nsh-trust.json').read_bytes())
                incomplete_args=args.copy();incomplete_args[4]=str(incomplete)
                self.assertNotEqual(subprocess.run(incomplete_args,capture_output=True).returncode,0)
                self.assertFalse((incomplete/'nsh-trust.json.bak').exists())
                a=subprocess.Popen(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE);b=subprocess.Popen(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
                _,ea=a.communicate();_,eb=b.communicate();self.assertEqual((a.returncode,b.returncode),(0,0),(ea,eb))
                v=store(db,cap);self.assertEqual(v.db.execute('select count(*) from activations').fetchone()[0],2)
                self.assertEqual(v.open(APP)[2],{'total':31000,'weights':[3,2,1]});self.assertEqual(v.reopen(APP,cap),two);v.close()
                self.assertNotEqual(probe('verify',trust,FIX/'1.nshpkg',cap).returncode,0)
        with tempfile.TemporaryDirectory(prefix='pawko-trust-missing-') as d:
            self.assertNotEqual(probe('verify',Path(d)/'never-initialized',FIX/'2.nshpkg',cap).returncode,0)

if __name__=='__main__':
    if len(sys.argv)>1 and sys.argv[1]=='child':child(sys.argv[2],Path(sys.argv[3]),json.loads(sys.argv[4]),sys.argv[5],sys.argv[6]=='yes')
    else: unittest.main()
