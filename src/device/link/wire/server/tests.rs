use super::*;
use crate::{device::audio::pair, workspace::unique};
use std::thread;

fn run<T: Send>(s: &mut Server, c: &Control, f: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| {
        let job = scope.spawn(f);
        while !job.is_finished() {
            s.poll(c);
            thread::yield_now();
        }
        job.join().unwrap()
    })
}

#[test]
fn separate_windows_review_no_remote_edits_and_revoke() {
    let path = std::env::temp_dir().join(unique());
    let client = Client(Some(path.clone()));
    assert!(client.list().is_empty());
    assert!(client.capture("../../etc/passwd").is_err());
    let (mut c, _) = pair(Kind::Rift);
    let mut a = Server::listen(Kind::Rift, &path).unwrap();
    let b = Server::listen(Kind::Wave, &path).unwrap();
    assert_eq!(client.list().len(), 2);
    let id = a.id.clone();
    let other = b.id.clone();
    assert_ne!(id, other);
    let home = a._lease.folder.clone();
    let q = run(&mut a, &c, || client.capture(&id)).unwrap();
    assert_eq!(q.program, c.snapshot());
    assert!(q.phrase.is_none());
    let mut sound = Program::factory(Kind::Rift, 33).unwrap();
    sound.bypass = true;
    sound.edo = 19;
    sound.output = 0.;
    let offer = || client.propose(&id, q.revision, vec![sound.clone()]);
    assert!(
        run(&mut a, &c, || client.propose(
            &id,
            0,
            vec![Program::factory(Kind::Wave, 5).unwrap()]
        ))
        .is_err()
    );
    assert!(
        run(&mut a, &c, || client.propose(
            &id,
            0,
            vec![sound.clone(); 3]
        ))
        .is_err()
    );
    run(&mut a, &c, offer).unwrap();
    assert_eq!(c.snapshot(), q.program);
    assert_eq!(a.pending()[0], Program::factory(Kind::Rift, 33).unwrap());
    assert!(run(&mut a, &c, offer).is_err());
    a.dismiss();
    c.load(Program::factory(Kind::Rift, 8).unwrap()).unwrap();
    assert!(run(&mut a, &c, offer).is_err());
    assert!(a.pending().is_empty());
    drop(a);
    assert!(!home.exists());
    assert!(!client.open(&id));
    assert!(client.capture(&id).is_err());
    assert!(client.open(&other));
    drop(b);
    fs::remove_dir(path).unwrap();
}

#[test]
fn wrong_token_stale_markers_and_truncated_frames_fail_closed() {
    let path = std::env::temp_dir().join(unique());
    let (c, _) = pair(Kind::Wave);
    let mut s = Server::listen(Kind::Wave, &path).unwrap();
    let client = Client(Some(path.clone()));
    let name = path.join(format!("{}.link", unique()));
    fs::write(
        &name,
        serde_json::to_string(&Info {
            kind: Kind::Wave,
            proof: random().unwrap(),
        })
        .unwrap(),
    )
    .unwrap();
    assert_eq!(client.list().len(), 1);
    fs::remove_file(name).unwrap();
    assert!(
        s.reply(
            &c,
            Request {
                proof: random().unwrap(),
                command: Command::Capture
            }
        )
        .is_err()
    );
    for bytes in [&[0xff; 4][..], &[0, 0, 0, 40, 9], &[0, 0, 0, 1, 1, 1]] {
        let mut bad = UnixStream::connect(s._lease.folder.join("patch")).unwrap();
        bad.write_all(bytes).unwrap();
        drop(bad);
        s.poll(&c);
        assert!(s.peer.is_none());
        assert!(s.pending().is_empty());
    }
    let id = s.id.clone();
    assert_eq!(
        run(&mut s, &c, || client.capture(&id)).unwrap().program,
        c.snapshot()
    );
    drop(s);
    fs::remove_dir(path).unwrap();
}
