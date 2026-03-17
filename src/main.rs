use std::{
    collections::HashMap,
    fs::File,
    io::{BufReader, ErrorKind, Read},
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    sync::Arc,
};

use sha2::{Digest, Sha256};
use tokio::{
    io::AsyncWriteExt,
    sync::{Mutex, Semaphore},
    task::JoinSet,
};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let output_type = std::env::var("OUTPUT_TYPE").unwrap_or("VISUAL".to_owned());
    let n_max_fds = std::env::var("MAX_FDS")
        .unwrap_or("255".to_owned())
        .parse::<usize>()
        .unwrap_or(255);
    let hashes: Arc<Mutex<HashMap<Vec<u8>, Vec<String>>>> =
        Arc::new(Mutex::new(HashMap::default()));
    let max_open_files = Arc::new(Semaphore::new(n_max_fds));

    let mut join_handles: JoinSet<std::io::Result<()>> = JoinSet::new();
    for arg in std::env::args().skip(1) {
        let Ok(path) = arg.parse::<PathBuf>();
        if path.is_dir() {
            for entry in path.read_dir()? {
                let entry = entry?;
                if !entry.file_type()?.is_file() {
                    continue;
                }
                let filename = entry.file_name();
                let hashes_handle = hashes.clone();
                let fd_limit_counter = max_open_files.clone();
                let ot = output_type.clone();
                if output_type == "VISUAL" {
                    eprint!("Spawning hasher thread for {entry:?}\r");
                }
                join_handles.spawn(async move {
                    let permit = fd_limit_counter.acquire().await.unwrap();
                    let f = File::open(entry.path())?;
                    let fh = get_file_hash(&f).await?;
                    drop(f);
                    drop(permit);
                    let mut h_lock = hashes_handle.lock().await;
                    match h_lock.get_mut(&fh) {
                        Some(list) => {
                            if ot == "DUPLICATES" {
                                tokio::io::stdout()
                                    .write(&[filename.as_bytes(), b"\n"].concat())
                                    .await
                                    .unwrap();
                            }
                            list.push(filename.into_string().unwrap());
                        }
                        None => {
                            if ot == "UNIQUE" {
                                tokio::io::stdout()
                                    .write(&[filename.as_bytes(), b"\n"].concat())
                                    .await
                                    .unwrap();
                            }
                            h_lock.insert(fh, vec![filename.into_string().unwrap()]);
                        }
                    };

                    Ok(())
                });
            }
        } else if path.is_file() {
            let filename = path
                .file_name()
                .unwrap()
                .to_os_string()
                .into_string()
                .unwrap();
            if output_type == "VISUAL" {
                eprint!("Spawning hasher thread for {filename:?}\r");
            }

            let hashes_handle = hashes.clone();
            let fd_limit_counter = max_open_files.clone();
            join_handles.spawn(async move {
                let permit = fd_limit_counter.acquire();
                let f = File::open(path.clone())?;
                let fh = get_file_hash(&f).await?;
                drop(f);
                drop(permit);
                let mut h_lock = hashes_handle.lock().await;
                match h_lock.get_mut(&fh) {
                    Some(list) => list.push(filename),
                    None => {
                        h_lock.insert(fh, vec![filename]);
                    }
                }
                Ok(())
            });
        }
    }
    if output_type == "VISUAL" {
        eprint!("\nProcessing files\r");
    }
    for res in join_handles.join_all().await {
        //there's probably a smarter way to do this i hope
        res?;
    }
    if output_type == "VISUAL" {
        let (mut dupes, mut uniq, mut total) = (0, 0, 0);
        for (k, v) in hashes.lock().await.iter() {
            if v.len() == 1 {
                println!(
                    "{} >> file {} is unique",
                    k.iter()
                        .fold(String::default(), |acc, b| acc + &format!("{b:02X}")),
                    v[0]
                );
                uniq += 1;
                total += 1;
            } else {
                println!(
                    "{} >> {:?} {} of {}",
                    k.iter()
                        .fold(String::default(), |acc, b| acc + &format!("{b:02X}")),
                    v.iter().skip(1).collect::<Vec<&String>>(),
                    (if v.len() == 2 {
                        "is a duplicate"
                    } else {
                        "are duplicates"
                    }),
                    v[0]
                );
                uniq += 1;
                dupes += v.len() - 1;
                total += v.len();
            }
        }
        println!(
            "Scan complete: out of {total} files, {uniq} were unique and {dupes} were redundant."
        );
    }
    Ok(())
}
async fn get_file_hash(f_handle: &File) -> std::io::Result<Vec<u8>> {
    let mut file_bytes = vec![];
    BufReader::new(f_handle)
        .read_to_end(&mut file_bytes)
        .map_err(|_| std::io::Error::new(ErrorKind::Interrupted, "Failed to read file"))?;
    Ok(Sha256::digest(&file_bytes).to_vec())
}
