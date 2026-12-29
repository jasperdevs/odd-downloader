//! What Tab offers in each shell: commands, options, and the choices of an option. Else files.

use std::fmt::Write;

use crate::{Command, CommandLine, Opt};

pub(crate) fn of(program: &CommandLine, shell: &str) -> Option<String> {
    let template = match shell.to_lowercase().as_str() {
        "powershell" | "pwsh" => POWERSHELL,
        "bash" => BASH,
        "zsh" => ZSH,
        "fish" => return Some(fish(program)),
        _ => return None,
    };
    let mut names: Vec<&str> = program.every().map(Command::name).collect();
    names.push("help");
    // Without a command, the options of the usual one.
    let none = program.usual_command().map_or(String::new(), options);
    let (mut choices, mut all) = (Vec::new(), Vec::new());
    let powershell = template == POWERSHELL;
    for command in program.every() {
        let (name, options) = (command.name(), options(command));
        all.push(if powershell {
            format!("        '{name}' = '{options}'")
        } else {
            format!("                        {name}) given='{options}' ;;")
        });
        for option in command.options.iter().filter(|option| option.has_choices()) {
            let given = join(option.choices());
            for typed in [Some(option.name), option.short].into_iter().flatten() {
                choices.push(if powershell {
                    format!("        '{name} {typed}' = '{given}'")
                } else {
                    format!("        '{name} {typed}') given='{given}' ;;")
                });
            }
        }
    }
    let text = template.replace("@choices", &choices.join("\n")).replace("@options", &all.join("\n"));
    Some(text.replace("@none", &none).replace("@names", &names.join(" ")).replace("@name", program.name))
}

fn join<'a>(all: impl Iterator<Item = &'a str>) -> String {
    all.collect::<Vec<_>>().join(" ")
}

fn options(command: &Command) -> String {
    join(command.all().map(|option| option.name))
}

fn fish(program: &CommandLine) -> String {
    let name = program.name;
    let files = if program.usual_command().is_none() { " -f" } else { "" };
    let mut to = format!("function __{name}_first; test (count (commandline -opc)) -eq 1; end");
    for command in program.every() {
        let about = quoted(command.about);
        _ = write!(to, "\ncomplete -c {name} -n __{name}_first{files} -a {} -d {about}", command.name());
    }
    for command in program.every() {
        for option in command.all() {
            let Opt { short, about, .. } = *option;
            let long = &option.name[2..];
            _ = write!(to, "\ncomplete -c {name} -n '__fish_seen_subcommand_from {}' -l {long}", command.name());
            if let Some(short) = short {
                _ = write!(to, " -s {}", &short[1..]);
            }
            if option.has_choices() {
                _ = write!(to, " -x -a '{}'", join(option.choices()));
            } else if option.has_value() {
                to += " -r";
            }
            _ = write!(to, " -d {}", quoted(about));
        }
    }
    to
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

const POWERSHELL: &str = r#"Register-ArgumentCompleter -Native -CommandName @name -ScriptBlock {
    param($word, $line, $cursor)
    $options = @{
@options
    }
    $choices = @{
@choices
    }
    $words = @($line.CommandElements | Where-Object { $_.Extent.EndOffset -lt $cursor } | ForEach-Object { "$_" })
    $command = if ($words.Count -gt 1) { $words[1] } else { '' }
    $given = $choices["$command $($words[-1])"]
    if (-not $given) {
        if ($words.Count -eq 1 -or $command -eq 'help') { $given = '@names' }
        if ("$word".StartsWith('-')) { $given = if ($options[$command]) { $options[$command] } else { '@none --help' } }
    }
    "$given".Split(' ') | Where-Object { $_ -and $_.StartsWith("$word") } | ForEach-Object {
        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
    }
}"#;

const BASH: &str = r#"_@name() {
    local word=${COMP_WORDS[COMP_CWORD]} last=${COMP_WORDS[COMP_CWORD-1]} command= given=
    [ "$COMP_CWORD" -gt 1 ] && command=${COMP_WORDS[1]}
    case "$command $last" in
@choices
        *)
            case $word in
                -*)
                    case $command in
@options
                        *) given='@none --help' ;;
                    esac ;;
                *) case $command in ''|help) given='@names' ;; esac ;;
            esac ;;
    esac
    COMPREPLY=($(compgen -W "$given" -- "$word"))
}
complete -o default -F _@name @name"#;

const ZSH: &str = r#"#compdef @name
_@name() {
    local word=${words[CURRENT]} last=${words[CURRENT-1]} command= given=
    (( CURRENT > 2 )) && command=${words[2]}
    case "$command $last" in
@choices
        *)
            case $word in
                -*)
                    case $command in
@options
                        *) given='@none --help' ;;
                    esac ;;
                *) case $command in ''|help) given='@names' ;; esac ;;
            esac ;;
    esac
    [[ -n $given ]] && compadd -- ${=given}
    [[ -z $given || -z $command ]] && _files
}
if [ "$funcstack[1]" = "_@name" ]; then _@name "$@"; else compdef _@name @name; fi"#;
