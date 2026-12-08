use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as M;
fn main() {
    match padrs_win::media::now_playing(true) {
        Ok(Some((n, c))) => println!("{:?} cover={}", n, c.map(|c| c.0.len()).unwrap_or(0)),
        Ok(None) => println!("aucune session"),
        Err(e) => println!("erreur: {e}"),
    }
    let mgr = M::RequestAsync().unwrap().join().unwrap();
    let list = mgr.GetSessions().unwrap();
    println!("sessions systeme: {}", list.Size().unwrap());
    for s in list { println!(" - {:?}", s.SourceAppUserModelId().unwrap()); }
}
