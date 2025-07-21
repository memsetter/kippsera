use std::{
    env,
    fs::File,
    path::PathBuf,
    sync::Arc,
    sync::Mutex,
    io::BufWriter,
    io::Write,
    io::BufRead,
};

use std::collections::HashSet;
use kipp::{ Kipp, SelectInput, UpdateInput };

const TAG_PREFIX: char = '@';

fn get_icon_file() -> File {
    let path = {
        let mut path = PathBuf::new();
        path.push(env::current_dir().unwrap());
        path.push("db");
        path.set_extension("png");
        path
    };

    File::open(path).unwrap()
}

struct Setup {
    name: String,
    addr: String,
    config: Vec<String>,
}

fn get_setup(name: String, addr: String) -> Result<Setup, String> {
    let config = {
        let path = {
            let mut path = PathBuf::new();
            path.push(env::current_dir().unwrap());
            path.push(format!("kipp-{}.cfg", name));
            path
        };

        if !path.exists() {
            return Err(format!("Config file not found: {}", path.display()));
        }

        let file = File::open(path).unwrap();
        let reader = std::io::BufReader::new(file);
        reader.lines().map(|l| l.unwrap()).collect::<Vec<_>>()
    };

    Ok(Setup { name, addr, config })
}

fn make_config_file(name: &str) {
    let path = {
        let mut path = PathBuf::new();
        path.push(env::current_dir().unwrap());
        path.push(format!("kipp-{}.cfg", name));
        path
    };

    let file = File::create(path).unwrap();
    let mut writer = BufWriter::new(file);
    _ = writeln!(writer, "f");
    _ = writeln!(writer, "kipp-{}-tags", name);
    _ = writeln!(writer, "kipp-{}-objs", name);
}

pub fn run() -> ! {
    let args = env::args().collect::<Vec<_>>();
    if args.len() < 3 {
        eprintln!("Usage: {} <name> <address:port>", args[0]);
        std::process::exit(0);
    }

    let setup = get_setup(args[1].clone(), args[2].clone());

    if setup.is_err() { // the only reason is the config file not found
        println!("Do you want to create a DB config with the name \"{}\"? (y/n): ", args[1]);
        let mut input = String::new();
        std::io::stdin().read_line(&mut input).unwrap();
        if input.trim() == "y" {
            make_config_file(&args[1]);
            println!("Config file created. Specify config name \"{}\" to use it.", args[1]);
        }

        std::process::exit(0);
    }

    let setup = setup.unwrap();
    let name = setup.name.clone();
    let port = setup.addr.split(':').last().unwrap().to_string();

    println!("Starting entity [{}] on [{}]...", setup.name, setup.addr);

    let kipp =
        Arc::new(
            Mutex::new(
                Kipp::new(&setup.name, true, &setup.config)
                    .unwrap_or_else(|e| {
                        eprintln!("Entity creation failed: {}", e);
                        std::process::exit(1);
                    })
            )
        );

    let handler = move |request: &rouille::Request| {
        // cloning Arc
        let kipp = kipp.clone();

        // icon get
        if (true, true) == (
            request.method() == "GET",
            request.url().as_str() == "/favicon.ico"
        ) {
            rouille::Response::from_file("image/png", get_icon_file());
        }

        // other requests
        let mut final_page_data: Box<dyn AsHtml> = Box::new(
            GeneralPageData::new(
                name.to_owned(),
                port.to_owned()
            )
        );

        match request.method() {
            "POST" => {
            // one-object update
                /*
                    https://docs.rs/rouille/latest/rouille/input/post/index.html
                */
                let input = rouille::post_input!(request, { object: String, tags: String, });
                if let Ok(input) = input {
                    // kipp
                    let result = kipp.lock().unwrap().update(
                        UpdateInput::Separated {
                            tags: input
                                .tags
                                .split_whitespace()
                                .map(|w| {
                                    let mut ww = w.to_string();
                                    ww.remove(0);
                                    ww
                                }).collect(),
                            objs: vec![input.object],
                        },
                        None
                    );
                    // page
                    if result.is_ok() {
                        // add successful update page here
                    } else {
                        // add erroneous update page here
                    }
                }
            },
            "GET" => {
                if let Some(inp) = request.get_param("query") {
                    if !inp.is_empty() {
                        if inp.contains(TAG_PREFIX) {
                        // update
                            if inp.split_whitespace().all(|word| word.starts_with(TAG_PREFIX)) {
                            // go to the one-object update page
                                let tags_vec = inp.split_whitespace().map(|word| {
                                    let mut w = word.to_string();
                                    w.remove(0);
                                    w
                                }).collect::<Vec<_>>();

                                final_page_data = Box::new(
                                    GeneralPageData::new(
                                        name.to_owned(),
                                        port.to_owned(),
                                    ).to_update_one_object_page_data(tags_vec)
                                );
                            } else {
                            // regular update
                                let result = kipp.lock().unwrap().update(UpdateInput::SingleString(inp), Some(TAG_PREFIX));

                                // page
                                if result.is_ok() {
                                    // add successful update page here
                                } else {
                                    // add erroneous update page here
                                }
                            }
                        } else {
                        // select
                            let result = kipp.lock().unwrap().select(SelectInput::SingleString(inp.clone()));

                            // page
                            if let Ok(result) = result {
                                // unwrap Options with objects' tags
                                let r = result.into_iter().map(|(o, op_ts)| {
                                    (
                                        String::from(o),
                                        if let Some(ts) = op_ts {
                                            ts.into_iter().map(|t| String::from(t)).collect::<HashSet<_>>()
                                        } else {
                                            HashSet::<String>::new()
                                        }
                                    )
                                }).collect::<Vec<_>>();

                                final_page_data = Box::new(
                                    GeneralPageData::new(
                                        name.to_owned(),
                                        port.to_owned()
                                    ).to_select_page_data(inp.into(), r)
                                );

                            } else {
                                // add erroneous select page here
                            }
                        }
                    }
                }
            },
            _ => {},
        }

        rouille::Response::html((*final_page_data).as_html())
    };

    let server = rouille::Server::new(setup.addr, handler);
    server.unwrap().run();

    std::process::exit(0);
}

mod htmls {
    // $db, $port, $query_text, $records
    pub const GENERAL_PAGE_HTML: &'static str = r#"
        <!DOCTYPE html>
        <html>
            <head>
                <style>
                    input[type=text] {
                        width: 100%;
                        padding: 12px 20px;
                        margin: 8px 0;
                        box-sizing: border-box;
                        border: none;
                        background-color: #34495E;
                        color: white;
                    }
                </style>
                <style>
                    table {
                        font-family: courier, sans-serif;
                        border-collapse: collapse;
                        width: 100%;
                    }
                    td,
                    th {
                        border: 0px solid #4D6379;
                        text-align: left;
                        padding: 8px;
                    }
                    tr:nth-child(even) {
                        background-color: #4D6379;
                        color: #C7C5C5;
                        font-size: 13px;
                        font-family: 'Courier New', monospace;
                    }
                    tr:nth-child(odd) {
                        background-color: #C7C5C5;
                        font-size: 16px;
                        font-family: 'Courier New', monospace;
                        vertical-align: top;
                    }
                </style>
            </head>
            <body style="background-color:#4D6379;">
                <span style="font-size: 30px;">
                    <span style="font-family: Courier">
                [$db]
                    </span>
                </span>
                <span style="font-size: 13px;">
                    <span style="font-family: 'Courier New', monospace;">
                :$port
                    </span>
                </span>
                <form action="/" method="get">
                    <input type="text" autofocus style="font-family: Courier" id="fname" name="query" placeholder=">">
                </form>
                <p>
                <span style="font-size: 12px;">
                    <span style="font-family: Helvetica">
                Kipp, 2025.
                    </span>
                </span>
                </p>
            </body>
        </html>
    "#;

    // $db, $port, $query_text, $records
    pub const SELECT_PAGE_HTML: &'static str = r#"
        <!DOCTYPE html>
        <html>
            <head>
                <style>
                    input[type=text] {
                        width: 100%;
                        padding: 12px 20px;
                        margin: 8px 0;
                        box-sizing: border-box;
                        border: none;
                        background-color: #34495E;
                        color: white;
                    }
                </style>
                <style>
                    table {
                        font-family: courier, sans-serif;
                        border-collapse: collapse;
                        width: 100%;
                    }
                    td {
                        white-space:pre;
                        border: 0px solid #4D6379;
                        text-align: left;
                        padding: 8px;
                    },
                    th {
                        border: 0px solid #4D6379;
                        text-align: left;
                        padding: 8px;
                    }
                    tr:nth-child(even) {
                        background-color: #4D6379;
                        color: #C7C5C5;
                        font-size: 13px;
                        font-family: 'Courier New', monospace;
                    }
                    tr:nth-child(odd) {
                        background-color: #C7C5C5;
                        font-size: 16px;
                        font-family: 'Courier New', monospace;
                        vertical-align: top;
                    }
                </style>
            </head>
            <body style="background-color:#4D6379;">
                <span style="font-size: 30px;">
                    <span style="font-family: Courier">
                [$db]
                    </span>
                </span>
                <span style="font-size: 13px;">
                    <span style="font-family: 'Courier New', monospace;">
                :$port
                    </span>
                </span>
                <form action="/" method="get">
                    <input type="text" autofocus style="font-family: Courier" id="fname" name="query" placeholder=">">
                </form>
                <p>
                <span style="font-size: 20px;">
                    <span style="font-family: Courier; color: #C7C5C5;">
                Results for: $query_text
                    </span>
                </span>
                </p>
                <table>
                    $records
                </table>
                <p>
                <span style="font-size: 12px;">
                    <span style="font-family: Helvetica">
                Kipp, 2025.
                    </span>
                </span>
                </p>
            </body>
        </html>
    "#;

    // $obj_type, $object, $tags_spaced_list, $seq_num
    pub const SELECT_PAGE_TABLE_REC_HTML: &'static str = r#"
        <tr>
            <td style="width: 7px">$seq_num</td>
            <td style="width: 7px">$obj_type</td>
            <td>$object</td>
        </tr>
        <tr>
            <td></td>
            <td></td>
            <td>$tags_spaced_list</td>
        </tr>
    "#;

    // $db, $port, $tags
    pub const UPDATE_ONE_OBJECT_PAGE_HTML: &'static str = r#"
        <!DOCTYPE html>
        <html>
            <head>
                <style>
                    input[type=text] {
                        width: 100%;
                        padding: 12px 20px;
                        margin: 8px 0;
                        box-sizing: border-box;
                        border: none;
                        background-color: #34495E;
                        color: white;
                    }
                </style>
                <style>
                textarea {
                    width: 100%;
                    height: 300px;
                    padding: 12px 20px;
                    box-sizing: border-box;
                    border: none;
                    border-radius: 4px;
                    background-color: #34495E;
                    font-size: 16px;
                    resize: vertical;
                    color: white;
                }
                </style>
                <style>
                input[type=button], input[type=submit], input[type=reset] {
                background-color: #34495E;
                border: 1px solid #aaa;
                color: white;
                padding: 16px 64px;
                text-decoration: none;
                margin: 4px 2px;
                cursor: pointer;
                border-radius: 3px;
                box-shadow: none;
                }
                </style>
                <style>
                    table {
                        font-family: courier, sans-serif;
                        border-collapse: collapse;
                        width: 100%;
                    }
                    td,
                    th {
                        border: 0px solid #4D6379;
                        text-align: left;
                        padding: 8px;
                    }
                    tr:nth-child(even) {
                        background-color: #4D6379;
                        color: #C7C5C5;
                        font-size: 13px;
                        font-family: 'Courier New', monospace;
                    }
                    tr:nth-child(odd) {
                        background-color: #C7C5C5;
                        font-size: 16px;
                        font-family: 'Courier New', monospace;
                        vertical-align: top;
                    }
                </style>
            </head>
            <body style="background-color:#4D6379;">
                <span style="font-size: 30px;">
                    <span style="font-family: Courier">
                [$db]
                    </span>
                </span>
                <span style="font-size: 13px;">
                    <span style="font-family: 'Courier New', monospace;">
                :$port
                    </span>
                </span>
                <!--<form action="/" method="get">
                    <input type="text" style="font-family: Courier" id="ftags" name="tags" placeholder="<tags>" value="$tags" disabled>
                </form>-->
                <form action="/" method="post">
                    <input type="text" style="font-family: Courier" id="ftags" name="tags" placeholder="<tags>" value="$tags">
                    <textarea name="object" autofocus placeholder="<object body>"></textarea>
                    <input type="submit" value="Post" class="submitButton">
                </form>
                <p>
                <span style="font-size: 12px;">
                    <span style="font-family: Helvetica">
                Kipp, 2025.
                    </span>
                </span>
                </p>
            </body>
        </html>
        "#;
}

trait AsHtml {
    fn as_html(&self) -> String;
}
struct GeneralPageData {
    entity_name: String,
    tcp_port: String,
}
struct SelectPageData {
    general: GeneralPageData,
    request_text: String,
    response: Vec<(String, HashSet<String>)>,
}
#[allow(dead_code)]
struct UpdatePageData {
    general: GeneralPageData,
}
struct UpdateOneObjectPageData {
    general: GeneralPageData,
    tags: Vec<String>,
}

impl GeneralPageData {
    pub fn new(entity_name: String, tcp_port: String) -> Self {
        Self { entity_name, tcp_port }
    }
    pub fn to_select_page_data(self, request_text: String, response: Vec<(String, HashSet<String>)>) -> SelectPageData {
        SelectPageData { general: self, request_text, response }
    }
    pub fn to_update_page_data(self) -> UpdatePageData {
        #![allow(dead_code)]
        UpdatePageData { general: self }
    }
    pub fn to_update_one_object_page_data(self, tags: Vec<String>) -> UpdateOneObjectPageData {
        UpdateOneObjectPageData { general: self, tags }
    }
}

impl AsHtml for GeneralPageData {
    fn as_html(&self) -> String {
        htmls::GENERAL_PAGE_HTML.to_owned()
            .replace("$db", &self.entity_name)
            .replace("$port", &self.tcp_port)
    }
}

impl AsHtml for SelectPageData {
    fn as_html(&self) -> String {
        // records table
        let mut html_table = String::new();
         for obj_record in self.response.iter().enumerate() {
            html_table.push_str(htmls::SELECT_PAGE_TABLE_REC_HTML.to_owned()
                .replace("$obj_type", "#")
                .replace("$object", obj_record.1.0.as_str())
                .replace("$tags_spaced_list",
                    {
                        let mut tags_list = String::new();
                        for tag in obj_record.1.1.iter() {
                            tags_list.push_str(&tag);
                            tags_list.push(' ');
                        };
                        tags_list
                    }.as_str()
                )
                .replace("$seq_num", format!("{}", obj_record.0 + 1).as_str())
                .as_str()
            )
        }

        htmls::SELECT_PAGE_HTML.to_owned()
            .replace("$db", &self.general.entity_name)
            .replace("$port", &self.general.tcp_port)
            .replace("$query_text", &self.request_text)
            .replace("$records", &html_table)
    }
}

impl AsHtml for UpdateOneObjectPageData {
    fn as_html(&self) -> String {
        htmls::UPDATE_ONE_OBJECT_PAGE_HTML.to_owned()
            .replace("$db", &self.general.entity_name)
            .replace("$port", &self.general.tcp_port)
            .replace("$tags", {
                let mut tags = String::new();
                for tag in self.tags.iter() {
                    tags.push(TAG_PREFIX);
                    tags.push_str(tag);
                    tags.push(' ');
                }
                tags
            }.as_str())
    }
}