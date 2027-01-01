use edo::{
    Result,
    export::{self, Format},
    mcp,
    synth::Region,
    workspace::{Workspace, home},
};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

fn output(text: impl std::fmt::Display) -> Result<()> {
    match writeln!(io::stdout().lock(), "{text}") {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(e.to_string()),
        _ => Ok(()),
    }
}
fn usage() -> Result<()> {
    if edo::language::english() {
        return output(format_args!(
            "Lada {} by Mar Zinger · microtonal piano roll
edo [--workspace DIR] [gui | mcp [--wave | --rift] [--review-only] | mcp --vst | score | tools [--wave | --rift | --vst] [--review-only] | levels [PROJECT.lada] | export FILE | render PROJECT.lada FILE.wav | examples DIR | guide]
No arguments opens the editor. MCP uses JSON-RPC over stdio.
Use mcp --wave or mcp --rift for sound design. Add --review-only for proposals without direct score edits.
Use mcp --vst for proposals to open Lada Wave and Rift plug-in windows. Turn on MCP in the desired window first.
Export supports .wav, .mid (SMF 0), .midi (SMF 1), .tun (C to C), .scl, .kbm, .lada and .stems, .scala, .mpe or .midstems folders.
WAV loudness options: --lufs -16 [--peak -1] [--limit-db 0]. Measurements use JSON.
Pass --loop to render or export one loop without a tail (.wav and .stems).
Select a workspace with --workspace DIR or LADA_HOME. Override the language with LADA_LANG=en or ru.",
            env!("CARGO_PKG_VERSION")
        ));
    }
    output(format_args!(
        "Lada {} · микро­тональный редактор
edo [--workspace DIR] [gui | mcp [--wave | --rift] [--review-only] | mcp --vst | score | tools [--wave | --rift | --vst] [--review-only] | levels [PROJECT.lada] | export FILE | render PROJECT.lada FILE.wav | examples DIR | guide]
Без аргументов запускается окно приложения. mcp использует JSON-RPC по stdio.
Для работы со звуком запустите mcp --wave или mcp --rift. Добавьте --review-only для предложений без прямых изменений партитуры.
Для предложений звука в окнах VST3 запустите mcp --vst и включите MCP в нужном окне Wave или Rift.
export поддерживает .wav, .mid (SMF 0), .midi (SMF 1), .tun (C–C), .scl, .kbm, .lada и новые папки .stems, .scala, .mpe или .midstems.
Для настройки громкости WAV после пути добавьте --lufs -16 [--peak -1] [--limit-db 0]. Результат измерения выводится в JSON.
Для одного оборота между границами петли без хвоста добавьте --loop к render или export (.wav и .stems).
Для отдельной сессии задайте --workspace DIR или LADA_HOME.",
        env!("CARGO_PKG_VERSION")
    ))
}
fn export_flags(args: &[String]) -> Result<(bool, Option<edo::master::Target>)> {
    let (mut lufs, mut peak, mut limit) = (None, None, None);
    let mut cycle = false;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let value = match flag.as_str() {
            "--loop" if !cycle => {
                cycle = true;
                continue;
            }
            "--loop" => return Err("Параметр --loop повторяется".into()),
            "--lufs" => &mut lufs,
            "--peak" => &mut peak,
            "--limit-db" => &mut limit,
            _ => return Err(format!("Неизвестный параметр экспорта {flag}")),
        };
        if value.is_some() {
            return Err(format!("Параметр {flag} повторяется"));
        }
        *value = Some(
            args.next()
                .and_then(|v| v.parse::<f64>().ok())
                .ok_or_else(|| format!("После {flag} укажите число"))?,
        );
    }
    if lufs.is_none() && peak.is_none() && limit.is_none() {
        return Ok((cycle, None));
    }
    let target = edo::master::Target {
        lufs: lufs.ok_or("Для нормализации укажите --lufs")?,
        peak: peak.unwrap_or(-1.),
        limit_db: limit.unwrap_or(0.),
    };
    target.validate()?;
    Ok((cycle, Some(target)))
}
fn run() -> Result<()> {
    let mut args: Vec<_> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with("-psn_"))
        .collect();
    let dir = if let Some(i) = args.iter().position(|a| a == "--workspace") {
        if args
            .get(i + 1)
            .is_none_or(|v| v.is_empty() || v.starts_with("--"))
        {
            return Err("Укажите --workspace DIR".into());
        }
        let dir = args.remove(i + 1);
        args.remove(i);
        Some(PathBuf::from(dir))
    } else {
        None
    };
    let cmd = args.first().map_or("gui", String::as_str);
    let mode =
        if matches!(cmd, "mcp" | "tools") {
            match &args[1..] {
                [] => mcp::Mode::Direct,
                [flag] if flag == "--review-only" => mcp::Mode::Review,
                [flag] if flag == "--vst" => mcp::Mode::Vst,
                [flag] if flag == "--wave" => mcp::Mode::Wave,
                [flag] if flag == "--rift" => mcp::Mode::Rift,
                [a, b]
                    if (a == "--rift" && b == "--review-only")
                        || (b == "--rift" && a == "--review-only") =>
                {
                    mcp::Mode::RiftReview
                }
                [a, b]
                    if (a == "--wave" && b == "--review-only")
                        || (a == "--review-only" && b == "--wave") =>
                {
                    mcp::Mode::WaveReview
                }
                _ => return Err(
                    "Проверьте параметры MCP. Для режима предложений используйте mcp --review-only"
                        .into(),
                ),
            }
        } else {
            mcp::Mode::Direct
        };
    match cmd {
        "-h" | "--help" | "help" => return usage(),
        "-V" | "--version" => return output(format_args!("Lada {}", env!("CARGO_PKG_VERSION"))),
        "guide" if args.len() == 1 => return output(edo::guide::standalone()),
        "guide" => return Err("Для записи руководства укажите edo guide > Lada-guide.html".into()),
        "mcp" if mode == mcp::Mode::Vst => return mcp::serve_vst(),
        "tools" => {
            return output(serde_json::to_string_pretty(&mode.tools()).map_err(|e| e.to_string())?);
        }
        _ => {}
    }
    let open = if cmd == "gui" {
        Workspace::open_desktop
    } else {
        Workspace::open
    };
    let w = open(match dir {
        Some(d) => d,
        None => home()?,
    })?;
    match cmd {
        "mcp" => mcp::serve(&w, mode),
        "examples" => {
            let folder = Path::new(args.get(1).ok_or("Укажите новую папку примеров")?);
            std::fs::create_dir(folder).map_err(|e| e.to_string())?;
            for n in edo::tuning::POPULAR {
                let p = edo::etudes::project(n)?;
                export::export(
                    &w,
                    &p,
                    &folder.join(format!(
                        "{n:03} EDO — {}.lada",
                        p.title.split(" · ").next().unwrap()
                    )),
                    Format::Lada,
                    Region::default(),
                )?;
            }
            for demo in [
                edo::demo::study(),
                edo::demo::chamber(),
                edo::demo::radio()?,
                edo::showpiece::score()?,
            ] {
                export::export(
                    &w,
                    &demo,
                    &folder.join(format!("{}.lada", demo.title)),
                    Format::Lada,
                    Region::default(),
                )?;
            }
            output(folder.display())
        }
        "score" => output(serde_json::to_string_pretty(&w.read()?).map_err(|e| e.to_string())?),
        "levels" => {
            let project = if let Some(source) = args.get(1) {
                w.unbundle(Path::new(source))?
            } else {
                w.read()?.project
            };
            let render = edo::synth::Render::new(
                &project,
                Region::default(),
                &mut edo::synth::Cache::default(),
                &|s| w.audio(s),
            )?;
            let report = edo::meter::scan(render, 96, &mut |_| Ok(()))?;
            output(serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?)
        }
        "export" | "render" => {
            let (project, path) = if cmd == "export" {
                (
                    w.read()?.project,
                    Path::new(args.get(1).ok_or("Укажите путь экспорта")?),
                )
            } else {
                let p = w.unbundle(Path::new(args.get(1).ok_or("Укажите проект .lada")?))?;
                (p, Path::new(args.get(2).ok_or("Укажите путь экспорта")?))
            };
            let format = match path.extension().and_then(|s| s.to_str()) {
                Some("wav") => Format::Wav,
                Some("mid") => Format::Mid,
                Some("midi") => Format::Mid1,
                Some("midstems") => Format::Midstems,
                Some("mpe") => Format::Mpe,
                Some("scl") => Format::Scl,
                Some("kbm") => Format::Kbm,
                Some("tun") => Format::Tun,
                Some("scala") => Format::Scala,
                Some("lada") => Format::Lada,
                Some("stems") => Format::Stems,
                _ => return Err(
                    "Используйте расширение .wav, .mid, .midi, .tun, .scl, .kbm, .scala, .stems, .mpe, .midstems или .lada"
                        .into(),
                ),
            };
            if path.exists() {
                return Err(format!("Файл {} уже существует", path.display()));
            }
            let (cycle, master) = export_flags(&args[if cmd == "export" { 2 } else { 3 }..])?;
            let region = if cycle {
                Region::cycle(&project)
            } else {
                Region::default()
            };
            if let Some(target) = master {
                if !matches!(format, Format::Wav) {
                    return Err("Параметр --lufs доступен для WAV".into());
                }
                let report = edo::master::export(
                    &w,
                    &project,
                    path,
                    region,
                    target,
                    false,
                    &mut |_| Ok(()),
                )?;
                return output(serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
            }
            export::export(&w, &project, path, format, region)?;
            output(path.display())
        }
        "gui" => edo::desktop::run(w),
        "ui-stdio" => edo::desktop::harness(w),
        "ui-html" => output(edo::desktop::html()),
        _ => {
            usage()?;
            Err("Неизвестная команда".into())
        }
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("Lada: {}", edo::language::diagnostic(&e));
        std::process::exit(1);
    }
}
