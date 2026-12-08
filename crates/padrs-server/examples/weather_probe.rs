// Sonde : un appel météo seul, pour isoler un plantage éventuel de la pile TLS.
#[tokio::main]
async fn main() {
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(8)).build().unwrap();
    let url = "https://api.open-meteo.com/v1/forecast?latitude=48.8566&longitude=2.3522&current=temperature_2m,weather_code,wind_speed_10m";
    println!("requête…");
    match client.get(url).send().await {
        Ok(r) => println!("statut {}", r.status()),
        Err(e) => println!("erreur {e}"),
    }
}
