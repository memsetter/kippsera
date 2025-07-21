mod old;

use rouille::Response;
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::File,
    io::{BufRead, BufReader, BufWriter, Write},
    path::PathBuf,
    sync::{Arc, Mutex},
};

use kipp::{Kipp, SelectInput, UpdateInput};

const TAG_PREFIX: char = '@';

fn main() {
    /* Use `cargo run --features new` to run new version */
    #[cfg(feature = "new")]
    run();

    #[cfg(not(feature = "new"))]
    old::run();
}

fn run() -> ! {
    let args = env::args().collect::<Vec<_>>();
    if args.len() < 3 {
        eprintln!("Usage: {} <name> <address:port>", args[0]);
        std::process::exit(0);
    }

    let setup = get_setup(args[1].clone(), args[2].clone()).unwrap_or_else(|_error| {
        println!("Do you want to create a DB config with the name \"{}\"? (y/n): ", args[1]);
        let mut input = String::new();
        std::io::stdin().read_line(&mut input).unwrap();
        if input.trim() == "y" {
            make_config_file(&args[1]);
            println!("Config file created. Specify config name \"{}\" to use it.", args[1]);
        }
        std::process::exit(0);
    });
    println!("Starting entity [{}] on [{}]...", setup.name, setup.addr);

    let kipp =
        Arc::new(
            Mutex::new(
                Kipp::new(&setup.name, true, &setup.config).unwrap_or_else(|e| {
                    eprintln!("Entity creation failed: {e}");
                    std::process::exit(1);
                }),
            )
        );

    let k = kipp.clone();

    rouille::start_server(setup.addr, move |request| {
        rouille::router!(request,
            (GET) (/) => {
                Response::html(INDEX_HTML)
            },

            (POST) (/query) => {
                let input: QueryRequest = rouille::input::json_input(request).unwrap();
                if input.query.contains(TAG_PREFIX) {
                    match k.lock().unwrap()
                    .update(UpdateInput::SingleString(input.query), Some(TAG_PREFIX)) {
                        Ok(_) => Response::json(&serde_json::json!({"success": true})),
                        Err(e) => Response::text(format!("Insert error: {e}")).with_status_code(400),
                    }
                } else {
                    match k.lock().unwrap()
                    .select(SelectInput::SingleString(input.query)) {
                        Ok(res) => {
                            let out: Vec<ObjDto> = res.into_iter().map(|(obj, tags)| ObjDto {
                                content: obj.into(),
                                tags: tags.unwrap_or_default().into_iter().map(String::from).collect(),

                            }).collect();
                            Response::json(&out)
                        },
                        Err(e) => Response::text(format!("Query error: {e}")).with_status_code(400),
                    }
                }
            },
            _ => Response::empty_404()
        )
    });
}
struct Setup {
    name: String,
    addr: String,
    config: Vec<String>,
}

fn get_setup(name: String, addr: String) -> Result<Setup, String> {
    let path = PathBuf::from(format!("kipp-{name}.cfg"));
    if !path.exists() {
        return Err(format!("Config file not found: {}", path.display()));
    }
    let file = File::open(path).unwrap();
    let reader = BufReader::new(file);
    let config = reader.lines().map(|l| l.unwrap()).collect::<Vec<_>>();
    Ok(Setup { name, addr, config })
}

fn make_config_file(name: &str) {
    let path = PathBuf::from(format!("kipp-{name}.cfg"));
    let file = File::create(path).unwrap();
    let mut writer = BufWriter::new(file);
    writeln!(writer, "f\nkipp-{name}-tags\nkipp-{name}-objs").ok();
}

#[derive(Deserialize)]
struct QueryRequest {
    query: String,
}

#[derive(Serialize)]
struct ObjDto {
    content: String,
    tags: Vec<String>,
}

const INDEX_HTML: &str = include_str!("ui.html");