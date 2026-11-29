mod characters;

use arboard::Clipboard;
use clap::{ArgAction, Parser};
use std::collections::BTreeSet;
use std::io;
use std::process;

fn bounded_dimension(value: &str) -> Result<usize, String> {
    let value = value
        .parse::<usize>()
        .map_err(|_| "must be an integer".to_string())?;
    if (1..=1000).contains(&value) {
        Ok(value)
    } else {
        Err("must be between 1 and 1000".to_string())
    }
}

#[derive(Parser, Debug)]
#[command(author, version, about = None, long_about = None)]
struct Args {
    /// Text to convert into an emoji representation
    #[arg(long, short)]
    input: Option<String>,

    /// Width of spaces between emoji characters
    #[arg(long, short, default_value_t = 1, value_parser = bounded_dimension)]
    space_width: usize,

    /// Emoji used for the foreground (text)
    #[arg(long, short)]
    foreground_emoji: Option<char>,

    /// Emoji used for the background (empty spaces)
    #[arg(long, short)]
    background_emoji: Option<char>,

    /// Extra spacing between characters (in units of --space-width)
    #[arg(long, short, default_value_t = 1, value_parser = bounded_dimension)]
    character_spacing: usize,

    /// Print the generated emoji output to the console
    #[arg(long, short, action = ArgAction::SetTrue)]
    print_output: bool,
}

fn read_input(args: &Args) -> io::Result<String> {
    let mut input = String::new();
    if let Some(args_input) = &args.input {
        input = args_input.clone();
        println!("Text to emojify: {}", input.trim());
    } else {
        println!("Enter text to emojify:");
        io::stdin().read_line(&mut input)?;
    }
    Ok(input)
}

fn render(input: &str, args: &Args, emoji: char) -> Option<(String, Vec<char>)> {
    let emoji = emoji.to_string();
    let background_char = args.background_emoji.unwrap_or(' ');
    let background = background_char.to_string().repeat(args.space_width);
    let mut unsupported = BTreeSet::new();

    let mut matrices: Vec<Vec<String>> = Vec::new();

    for ch in input.trim().chars() {
        let key = ch.to_ascii_uppercase().to_string();
        if let Some(matrix) = characters::map().get(key.as_str()) {
            let modified_matrix: Vec<String> = matrix
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|&x| {
                            if x == 1 {
                                emoji.clone()
                            } else {
                                background.clone()
                            }
                        })
                        .collect::<String>()
                })
                .collect();

            if matrices.is_empty() {
                matrices = modified_matrix.into_iter().map(|r| vec![r]).collect();
            } else {
                for (i, row) in modified_matrix.into_iter().enumerate() {
                    matrices[i].push(row);
                }
            }
        } else if !ch.is_whitespace() {
            unsupported.insert(ch);
        }
    }

    if matrices.is_empty() {
        return None;
    }

    let character_spacing_units = args.character_spacing;
    let spacing = background_char
        .to_string()
        .repeat(args.space_width * character_spacing_units);

    let output_rows: Vec<String> = matrices
        .into_iter()
        .map(|rows| rows.join(&spacing))
        .collect();

    Some((output_rows.join("\n"), unsupported.into_iter().collect()))
}

fn main() {
    let args = Args::parse();

    let input = match read_input(&args) {
        Ok(input) => input,
        Err(error) => {
            eprintln!("Failed to read input: {error}");
            process::exit(1);
        }
    };

    let mut clipboard = match Clipboard::new() {
        Ok(clipboard) => clipboard,
        Err(error) => {
            eprintln!("Failed to access the clipboard: {error}");
            process::exit(1);
        }
    };

    let emoji = match args.foreground_emoji {
        Some(emoji) => emoji,
        None => match clipboard.get_text() {
            Ok(text) => text.chars().next().unwrap_or('🐼'),
            Err(_) => '🐼',
        },
    };

    let Some((result, unsupported)) = render(&input, &args, emoji) else {
        eprintln!("No characters recognized in input");
        process::exit(1);
    };

    if !unsupported.is_empty() {
        let characters: String = unsupported.iter().collect();
        eprintln!("Unsupported characters ignored: {characters}");
    }

    if let Err(error) = clipboard.set_text(&result) {
        eprintln!("Failed to copy result to the clipboard: {error}");
        process::exit(1);
    }

    println!("Copied generated emoji to clipboard");

    if args.print_output {
        println!("{result}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(input: &str) -> Args {
        Args::parse_from([
            "emojify",
            "--input",
            input,
            "--foreground-emoji",
            "X",
            "--space-width",
            "1",
        ])
    }

    #[test]
    fn renders_known_input_case_insensitively() {
        let args = args("a");
        let (result, unsupported) = render("a", &args, 'X').unwrap();

        assert!(result.lines().count() == 7);
        assert!(result.contains('X'));
        assert!(unsupported.is_empty());
    }

    #[test]
    fn reports_unsupported_characters() {
        let args = args("A中");
        let (_, unsupported) = render("A中", &args, 'X').unwrap();

        assert_eq!(unsupported, vec!['中']);
    }

    #[test]
    fn rejects_input_with_no_supported_characters() {
        let args = args("中");

        assert!(render("中", &args, 'X').is_none());
    }

    #[test]
    fn character_spacing_is_in_units_of_space_width() {
        let args = Args::parse_from([
            "emojify",
            "--input",
            "AB",
            "--foreground-emoji",
            "X",
            "--space-width",
            "2",
            "--character-spacing",
            "3",
        ]);

        let (result, _) = render("AB", &args, 'X').unwrap();
        let first_row = result.lines().next().unwrap();

        assert_eq!(first_row.matches(' ').count(), 34);
    }

    #[test]
    fn cli_rejects_zero_dimensions() {
        assert!(Args::try_parse_from(["emojify", "--input", "A", "--space-width", "0",]).is_err());
        assert!(
            Args::try_parse_from(["emojify", "--input", "A", "--character-spacing", "0",]).is_err()
        );
    }
}
