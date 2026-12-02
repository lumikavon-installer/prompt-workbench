use clap::{Parser, Subcommand};
use prompt_transport::{App, Error, Request, Server, VERSION};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
#[derive(Parser)]
#[command(
    version,
    name = "prompt-cli",
    about = "prompt local Unix Domain Socket client and service"
)]
struct Args {
    #[arg(long, env = "PROMPT_WORKBENCH_DATA_DIR")]
    data_dir: Option<PathBuf>,
    #[arg(long,default_value_t=30,value_parser=clap::value_parser!(u64).range(1..=600))]
    timeout: u64,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Start standalone service. Desktop also starts the same local service.
    Serve,
    /// Query by keyword, title, tag, category, scene or archive state.
    Search {
        query: Option<String>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        scene: Option<String>,
        #[arg(long)]
        archived: bool,
        #[arg(long)]
        favorite: bool,
        #[arg(long, default_value_t = 50)]
        limit: u32,
        #[arg(long, default_value_t = 0)]
        offset: u32,
    },
    Get {
        id: String,
    },
    /// Create from a JSON file (use - for stdin). Never place sensitive body text in shell history.
    Create {
        file: PathBuf,
    },
    Update {
        file: PathBuf,
    },
    Delete {
        id: String,
        #[arg(long)]
        revision: u64,
        #[arg(long)]
        confirm: bool,
    },
    Archive {
        id: String,
        #[arg(long)]
        revision: u64,
    },
    Restore {
        id: String,
        #[arg(long)]
        revision: u64,
    },
    Render {
        id: String,
        #[arg(long)]
        variables: Option<PathBuf>,
    },
    Optimize {
        id: String,
    },
    /// Invoke any documented method; params is a JSON file or - for stdin.
    Rpc {
        method: String,
        #[arg(long)]
        params: Option<PathBuf>,
    },
    Info,
}
fn load(p: &PathBuf) -> Result<Value, Error> {
    let mut input = String::new();
    if p.as_os_str() == "-" {
        std::io::stdin()
            .take((prompt_transport::MAX_FRAME + 1) as u64)
            .read_to_string(&mut input)
            .map_err(|_| Error::new("READ_FAILED", "Could not read stdin"))?;
    } else {
        let metadata = std::fs::symlink_metadata(p)
            .map_err(|_| Error::new("READ_FAILED", "Could not read JSON file metadata"))?;
        if !metadata.is_file() {
            return Err(Error::new(
                "INVALID_PATH",
                "Input must be a regular JSON file, not a link or device",
            ));
        }
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        let f = options
            .open(p)
            .map_err(|_| Error::new("READ_FAILED", "Could not read JSON file"))?;
        if !f
            .metadata()
            .map_err(|_| Error::new("READ_FAILED", "Could not inspect opened JSON file"))?
            .is_file()
        {
            return Err(Error::new(
                "INVALID_PATH",
                "Opened JSON input must be a regular file",
            ));
        }
        f.take((prompt_transport::MAX_FRAME + 1) as u64)
            .read_to_string(&mut input)
            .map_err(|_| Error::new("READ_FAILED", "Could not read JSON file"))?;
    }
    if input.len() > prompt_transport::MAX_FRAME {
        return Err(Error::new("FRAME_TOO_LARGE", "JSON input exceeds 1 MiB"));
    }
    serde_json::from_str(&input)
        .map_err(|_| Error::new("INVALID_JSON", "Input file must contain valid JSON"))
}
fn run(args: Args) -> Result<(), Error> {
    let dir = match args.data_dir {
        Some(v) => v,
        None => prompt_transport::default_data_dir()?,
    };
    if matches!(args.command, Command::Serve) {
        let app = Arc::new(App::open(dir)?);
        let _server = Server::start(app)?;
        eprintln!("prompt AF_UNIX service ready; stop with Ctrl+C.");
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    }
    let (method, params) = match args.command {
        Command::Search {
            query,
            title,
            tag,
            category,
            scene,
            archived,
            favorite,
            limit,
            offset,
        } => {
            let mut p = json!({"archived":archived,"limit":limit,"offset":offset});
            for (k, v) in [
                ("query", query),
                ("title", title),
                ("tag", tag),
                ("category", category),
                ("scene", scene),
            ] {
                if let Some(v) = v {
                    p[k] = json!(v)
                }
            }
            if favorite {
                p["favorite"] = json!(true)
            }
            ("prompts.list".into(), p)
        }
        Command::Get { id } => ("prompts.get".into(), json!({"id":id})),
        Command::Create { file } => ("prompts.create".into(), load(&file)?),
        Command::Update { file } => ("prompts.update".into(), load(&file)?),
        Command::Delete {
            id,
            revision,
            confirm,
        } => {
            if !confirm {
                return Err(Error::new(
                    "CONFIRMATION_REQUIRED",
                    "Permanent deletion requires --confirm; archive instead for reversible removal",
                ));
            }
            (
                "prompts.delete".into(),
                json!({"id":id,"revision":revision}),
            )
        }
        Command::Archive { id, revision } => (
            "prompts.archive".into(),
            json!({"id":id,"revision":revision}),
        ),
        Command::Restore { id, revision } => (
            "prompts.restore".into(),
            json!({"id":id,"revision":revision}),
        ),
        Command::Render { id, variables } => (
            "render".into(),
            json!({"id":id,"variables":match variables{Some(p)=>load(&p)?,None=>json!({})}}),
        ),
        Command::Optimize { id } => ("optimize".into(), json!({"id":id})),
        Command::Rpc { method, params } => (
            method,
            match params {
                Some(p) => load(&p)?,
                None => json!({}),
            },
        ),
        Command::Info => ("system.info".into(), json!({})),
        Command::Serve => unreachable!(),
    };
    let id = format!("cli-{}", std::process::id());
    let result = prompt_transport::call(
        &dir.join("prompt.sock"),
        Request {
            version: VERSION,
            id,
            method,
            params,
        },
        Duration::from_secs(args.timeout),
    )?;
    let output = serde_json::to_string_pretty(&result)
        .map_err(|_| Error::new("SERIALIZE", "Could not encode result"))?;
    std::io::stdout()
        .write_all(format!("{output}\n").as_bytes())
        .map_err(|_| Error::new("WRITE_FAILED", "Could not write output"))?;
    if !result.ok {
        std::process::exit(3)
    }
    Ok(())
}
fn main() {
    let args = match Args::try_parse() {
        Ok(args) => args,
        Err(e) => {
            if matches!(
                e.kind(),
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
            ) {
                let _ = e.print();
                return;
            }
            eprintln!(
                "{}",
                json!({"version":1,"ok":false,"error":{"code":"INVALID_ARGUMENTS","message":e.to_string()}})
            );
            std::process::exit(2)
        }
    };
    if let Err(e) = run(args) {
        eprintln!("{}", json!({"version":1,"ok":false,"error":e}));
        std::process::exit(2)
    }
}
