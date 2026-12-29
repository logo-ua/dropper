//! The server without the window, for trying the phone's page:
//!     cargo run --example serve -- <folder for received files> [files to offer…]
//! Prints the address; reads commands from the standard input:
//!     offer <path> | clear | new | quit | list

use kraplia_core::{hub, server, Config, Hub};
use std::io::BufRead;
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let folder = args.next().expect("a folder");
    std::fs::create_dir_all(&folder).unwrap();
    let wanted = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(48100);
    let listener = server::bind(wanted).await.unwrap();
    let second = server::bind(wanted + 1).await.unwrap();
    let (port, aside) = (listener.local_addr().unwrap().port(), second.local_addr().unwrap().port());
    let (hub, mut arrivals) = Hub::new(Config {
        token: std::env::var("TOKEN").unwrap_or_else(|_| hub::random_token()),
        folder,
        computer: "Ноутбук Олени".into(),
        language: std::env::var("LANGUAGE_CODE").unwrap_or_else(|_| "en".into()),
        host: std::env::var("HOST_NAME").unwrap_or_default(),
        port,
        aside,
    });
    hub.offer(args);
    tokio::spawn(server::serve(hub.clone(), listener));
    tokio::spawn(server::serve(hub.clone(), second));
    println!("http://127.0.0.1:{port}/d/{}/", hub.config().token);

    let (say, mut said) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || std::io::stdin().lock().lines().map_while(Result::ok).for_each(|l| drop(say.send(l))));
    let mut clock = tokio::time::interval(std::time::Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = clock.tick() => hub.tend().await,
            Some(batch) = arrivals.recv() => println!("arrived {}", batch.len()),
            Some(line) = said.recv() => match line.split_once(' ').unwrap_or((&line, "")) {
                ("offer", path) => println!("offered {}", hub.offer([PathBuf::from(path)])),
                ("clear", _) => hub.clear_finished(),
                ("new", _) => hub.configure(|c| c.token = hub::random_token()),
                ("list", _) => println!("{}", serde_json::to_string(&hub.overview()).unwrap()),
                ("quit", _) => break,
                _ => {}
            },
        }
    }
    hub.close().await;
}
