//! `words`: what of a repository's text is not translated yet, and where its
//! translations go (docs/translations.md).

use std::path::Path;
use std::process::ExitCode;

use words::{Answer, Catalogue, Language, Sources, Task};

/// What to do, by the name of its command.
struct Program;

impl Program {
    fn run(arguments: &[&str]) -> Result<String, String> {
        match arguments {
            ["next", repository, most, first, locales @ ..] => {
                let repository = Path::new(repository);
                let most = most.parse().map_err(|error| format!("{most}: {error}"))?;
                let first: Vec<_> = first.split(' ').collect();
                let task = Task::next(
                    &Sources::read(repository)?,
                    &Catalogue::of(repository),
                    &Language::all(locales.iter().copied()),
                    &first,
                    most,
                );
                Ok(task.to_string())
            }
            ["land", repository, task, answer] => {
                let repository = Path::new(repository);
                let answer = Answer::to(Task::of(&Self::read(task)?), &Self::read(answer)?);
                answer.land(&Sources::read(repository)?, &Catalogue::of(repository))
            }
            ["count", repository, locales @ ..] => {
                let repository = Path::new(repository);
                let sources = Sources::read(repository)?;
                let catalogue = Catalogue::of(repository);
                let all = sources.texts().len();
                let lines = Language::all(locales.iter().copied())
                    .into_iter()
                    .map(|language| {
                        let known = catalogue.known(&sources, &language);
                        let texts = sources.texts().iter();
                        let done = texts.filter(|text| known.contains(text.english())).count();
                        format!("{}: {done} of {all} texts\n", language.tag())
                    });
                Ok(lines.collect())
            }
            _ => Err(
                "usage: words next <repository> <most> <first crates> <locale>...\n       \
                      words land <repository> <task> <answer>\n       \
                      words count <repository> <locale>..."
                    .into(),
            ),
        }
    }

    fn read(path: &str) -> Result<String, String> {
        std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
    }
}

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match Program::run(&arguments) {
        Ok(said) => {
            print!("{said}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("words: {error}");
            ExitCode::FAILURE
        }
    }
}
