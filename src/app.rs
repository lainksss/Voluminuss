use crate::{audio, command};

pub fn run() -> windows::core::Result<()> {
    let interactive = std::env::args_os().nth(1).as_deref() == Some("--interactive".as_ref());
    audio::with_mixer(|channels| {
        for (index, channel) in channels.iter().enumerate() {
            report(index, channel);
        }
        if interactive {
            println!("Enter <index> <0..100|mute|unmute>, read or quit");
            for line in std::io::stdin().lines() {
                let Ok(input) = line else { break };
                match input.trim() {
                    "quit" => break,
                    "read" => {
                        for (index, channel) in channels.iter().enumerate() {
                            report(index, channel);
                        }
                    }
                    text => {
                        let Some((index, change)) = command::parse(text) else {
                            eprintln!("Invalid command");
                            continue;
                        };
                        let Some(channel) = channels.get(index) else {
                            eprintln!("Unknown channel");
                            continue;
                        };
                        if let Err(error) = channel.apply(change) {
                            eprintln!("Change failed: {error}");
                        }
                        report(index, channel);
                    }
                }
            }
        }
    })
}

fn report(index: usize, channel: &audio::Channel) {
    match channel.read() {
        Ok((volume, muted)) => println!("[{index}] {} | {volume}% | muted={muted}", channel.label),
        Err(error) => eprintln!("[{index}] unavailable: {error}"),
    }
}
