use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use clap::{Command, arg};

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> sarf::Result<()> {
    let matches = cli().get_matches();

    match matches.subcommand() {
        Some(("create", sub_matches)) => handle_create(sub_matches)?,
        Some(("list", sub_matches)) => handle_list(sub_matches)?,
        Some(("add", sub_matches)) => handle_add(sub_matches)?,
        Some(("remove", sub_matches)) => handle_remove(sub_matches)?,
        Some(("extract", sub_matches)) => handle_extract(sub_matches)?,
        _ => {
            todo!()
        }
    }

    Ok(())
}

fn cli() -> Command {
    Command::new("sarf")
        .about("A simple archiving format")
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(
            Command::new("create")
                .about("Creates empty archive")
                .arg(arg!(<archive> "Path to archive").value_parser(clap::value_parser!(PathBuf))),
        )
        .subcommand(
            Command::new("list")
                .about("Prints entries from archive to stdout")
                .arg(arg!(<archive> "Path to archive").value_parser(clap::value_parser!(PathBuf))),
        )
        .subcommand(
            Command::new("add")
                .about("Adds [path] to archive")
                .arg(arg!(<archive> "Path to archive").value_parser(clap::value_parser!(PathBuf)))
                .arg(
                    arg!([path] "Path to target")
                        .value_parser(clap::value_parser!(PathBuf))
                        .required(true),
                ),
        )
        .subcommand(
            Command::new("remove")
                .about("Removes [path] from archive")
                .arg(arg!(<archive> "Path to archive").value_parser(clap::value_parser!(PathBuf)))
                .arg(arg!([path] "Path to target inside archive").required(true)),
        )
        .subcommand(
            Command::new("extract")
                .about("Extracts [path] from archive to [output]")
                .arg(arg!(<archive> "Path to archive").value_parser(clap::value_parser!(PathBuf)))
                .arg(arg!([path] "Path to target inside archive").required(true))
                .arg(
                    arg!(-o --out [output] "Path to output")
                        .value_parser(clap::value_parser!(PathBuf)),
                ),
        )
}

fn handle_create(sub_matches: &clap::ArgMatches) -> sarf::Result<()> {
    let archive = sub_matches.get_one::<PathBuf>("archive").expect("required");
    sarf::create_archive(archive)?;
    Ok(())
}

fn handle_list(sub_matches: &clap::ArgMatches) -> sarf::Result<()> {
    let archive = sub_matches.get_one::<PathBuf>("archive").expect("required");
    let entries = sarf::list_archive(archive)?;

    println!("Permissions\tSize\tDate Modified\tName");
    for entry in entries {
        print!("{}\t", fmt_mode(&entry));
        print!(
            "{}\t",
            if entry.kind == sarf::EntryKind::File {
                fmt_size(entry.data_len)
            } else {
                "-".into()
            }
        );
        print!("{}\t", fmt_mtime(entry.mtime));
        print!("{}", entry.path);
        println!()
    }

    Ok(())
}

fn handle_add(sub_matches: &clap::ArgMatches) -> sarf::Result<()> {
    let archive = sub_matches.get_one::<PathBuf>("archive").expect("required");
    let target = sub_matches.get_one::<PathBuf>("path").expect("required");

    let stored_as = compute_stored_as(target)?;
    let archive_realpath = ensure_archive_realpath(archive)?;

    let ctx = AddCtx {
        archive,
        archive_realpath: &archive_realpath,
    };
    recursive_add_path(&ctx, target, &stored_as)?;

    println!("added {stored_as}");

    Ok(())
}

fn handle_remove(sub_matches: &clap::ArgMatches) -> sarf::Result<()> {
    let archive = sub_matches.get_one::<PathBuf>("archive").expect("required");
    let target = sub_matches.get_one::<String>("path").expect("required");

    sarf::remove_entry(archive, target)?;
    println!("removed {target}");

    Ok(())
}

fn handle_extract(sub_matches: &clap::ArgMatches) -> sarf::Result<()> {
    let archive = sub_matches.get_one::<PathBuf>("archive").expect("required");
    let target = sub_matches.get_one::<String>("path").expect("required");
    let output = sub_matches
        .get_one::<PathBuf>("out")
        .cloned()
        .unwrap_or(PathBuf::from(target));

    sarf::extract_one(archive, target, &output)?;
    println!("extracted {target} to {}", output.to_str().unwrap());

    Ok(())
}

struct AddCtx<'a> {
    archive: &'a Path,
    archive_realpath: &'a Path,
}

fn ensure_archive_realpath(archive: &Path) -> sarf::Result<PathBuf> {
    match std::fs::canonicalize(archive) {
        Ok(p) => Ok(p),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            sarf::create_archive(archive)?;
            Ok(std::fs::canonicalize(archive)?)
        }
        Err(e) => Err(e.into()),
    }
}

fn recursive_add_path(ctx: &AddCtx<'_>, current: &Path, stored_as: &str) -> sarf::Result<()> {
    let root_meta = std::fs::symlink_metadata(current)?;
    let root_ft = root_meta.file_type();

    if root_ft.is_dir() {
        sarf::add_dir(ctx.archive, current, stored_as)?;

        for entry in std::fs::read_dir(current)? {
            let entry = entry?;
            let entry_path = entry.path();

            let entry_file_name = entry.file_name();
            let entry_file_name = entry_file_name
                .to_str()
                .ok_or(sarf::Error::BadPath("not utf-8".into()))?;
            let entry_file_name = entry_file_name.replace('\\', "/");

            let entry_stored_as = join_stored_path(stored_as, &entry_file_name);

            let meta = std::fs::symlink_metadata(&entry_path)?;
            let ft = meta.file_type();

            if ft.is_dir() {
                recursive_add_path(ctx, &entry_path, &entry_stored_as)?;
            } else if ft.is_file() {
                recursive_add_file(ctx, &entry_path, &entry_stored_as)?;
            } else if ft.is_symlink() {
                eprintln!("skipping symlink {}", entry_path.display());
            }
        }
    } else if root_ft.is_file() {
        recursive_add_file(ctx, current, stored_as)?;
    } else if root_ft.is_symlink() {
        eprintln!("skipping symlink {}", current.display());
    }

    Ok(())
}

fn recursive_add_file(ctx: &AddCtx<'_>, src: &Path, stored_as: &str) -> sarf::Result<()> {
    let entry_realpath = std::fs::canonicalize(src)?;
    if ctx.archive_realpath == entry_realpath {
        return Ok(());
    }

    sarf::add_file(ctx.archive, src, stored_as)?;

    Ok(())
}

fn join_stored_path(parent: &str, child: &str) -> String {
    if parent.is_empty() {
        return String::from(child);
    }

    format!("{parent}/{child}")
}

fn mode_str(mode: u32) -> String {
    let bits = [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'),
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'),
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'),
    ];

    bits.iter()
        .map(|(bit, ch)| if mode & bit != 0 { *ch } else { '-' })
        .collect()
}

fn fmt_mode(entry: &sarf::EntryMeta) -> String {
    let type_char = match entry.kind {
        sarf::EntryKind::Dir => 'd',
        sarf::EntryKind::File => '-',
    };
    format!("{}{}", type_char, mode_str(entry.mode))
}

fn fmt_mtime(mtime: i64) -> String {
    DateTime::<Utc>::from_timestamp(mtime, 0)
        .map(|dt| dt.format("%b %e %H:%M").to_string())
        .unwrap_or_else(|| '-'.into())
}

fn fmt_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "K", "M", "G", "T", "P"];

    let mut size = bytes as f64;
    let mut i = 0;

    while size >= 1024.0 && i < UNITS.len() - 1 {
        size /= 1024.0;
        i += 1;
    }

    if i == 0 {
        format!("{}{}", size, UNITS[0])
    } else {
        format!("{:.1}{}", size, UNITS[i])
    }
}

fn compute_stored_as(input: &Path) -> sarf::Result<String> {
    let s = input
        .to_str()
        .ok_or(sarf::Error::BadPath("not utf-8".into()))?;

    // strip leading './'
    let s = s.strip_prefix("./").unwrap_or(s);

    // strip leading '/'
    let s = s.strip_prefix("/").unwrap_or(s);

    // strip trailing '/'
    let s = s.strip_suffix("/").unwrap_or(s);

    // replace windows backslash
    let s = s.replace('\\', "/");

    // check if empty
    if s.is_empty() {
        return Err(sarf::Error::BadPath("empty".into()));
    }

    Ok(s.to_string())
}
