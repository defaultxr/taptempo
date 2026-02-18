extern crate termios;
extern crate ringbuffer;
use std::io;
use std::io::Read;
use std::io::Write;
use std::env;
use std::process;
use std::time::Instant;
use ringbuffer::{AllocRingBuffer, RingBuffer};
use termios::{Termios, TCSANOW, ECHO, ICANON, tcsetattr};

fn ringbuffer_average(ringbuffer: &impl RingBuffer<u128>) -> f64 {
    let sum: u128 = ringbuffer.iter().sum();
    (sum as f64) / (ringbuffer.len() as f64)
}

fn us_to_ms(us: f64) -> f64 {
    us / 1000.0
}

fn us_to_bpm(us: f64) -> f64 {
    1.0 / (us_to_ms(us) / 60000.0)
}

fn output(ringbuffer: &impl RingBuffer<u128>) -> String {
    let mb_since_last_us = ringbuffer.get_signed(-1);
    match mb_since_last_us {
        None => { return "Not enough data".to_string(); },
        Some(since_last_us) => {
            let len: usize = ringbuffer.len();
            let capacity: usize = ringbuffer.capacity();
            let since_last_ms: f64 = us_to_ms(*since_last_us as f64);
            let average_us: f64 = ringbuffer_average(ringbuffer);
            let ms: f64 = us_to_ms(average_us);
            let bpm: f64 = us_to_bpm(average_us);
            let hz: f64 = bpm/60.0;
            // let c_a = "\x1b[36m\x1b[1m"; // highlight (for averages)
            let c_a = "\x1b[32m\x1b[1m"; // averages (green+bold)
            let c_l = "\x1b[94m\x1b[1m"; // last (cyan+bold)
            let c_s = "\x1b[33m\x1b[1m"; // samples (yellow+bold)
            let c_r = "\x1b[m"; // reset
            format!("{c_r}BPM:{c_a}{bpm:>7.2}   {c_r}Hz:{c_a}{hz:>7.4}   {c_r}Δms:{c_a}{ms:>7.2}   {c_r}Lms:{c_l}{since_last_ms:>7.2}   {c_r}#:{c_s}{len:>2}/{capacity}{c_r}") // x̄ = average; • = last
        },
    }
}

fn print_synopsis() {
    let name = env!("CARGO_PKG_NAME");
    let version = env!("CARGO_PKG_VERSION");
    let authors = env!("CARGO_PKG_AUTHORS");
    println!("{name} v{version}, by {authors}");
}

fn print_help() {
    let name = env!("CARGO_PKG_NAME");
    let description = env!("CARGO_PKG_DESCRIPTION");
    println!(r#"{name} - {description}
Usage: {name} [arguments]

  -h/--help      - Print help and exit.
  -V/--version   - Print synopsis and exit.
  -s/--samples N - Specify number of inputs to average over (default: 16)."#);
} // -c/--color WHEN - Should color be used? (default: auto) // FIX: implement --color

fn error(msg: &str, code: i32) {
    let name = env!("CARGO_PKG_NAME");
    println!("{name}: Error: {msg}");
    process::exit(code);
}

fn main() {
    let mut samples = 16;
    // parse command line arguments
    let mut args = env::args().skip(1).peekable();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            },
            "-V" | "--version" => {
                print_synopsis();
                return;
            },
            "-s" | "--samples" => {
                let val = args.peek();
                match val {
                    Some(val) => {
                        match val.parse::<usize>() {
                            Ok(num) => samples = num,
                            Err(_) => error("--samples requires a positive integer value.", 255),
                        }
                        args.next();
                    },
                    _ => {
                        error("--samples requires a value.", 255);
                    }
                }
            },
            _ => {
                error(format!("Unknown argument: {arg}").as_str(), 255);
            }
        }
    }
    // 'echo' closure
    let mut prev = 0;
    let mut echo = |text: &str| {
        print!("\r");
        for _ in 0..prev {
            print!(" ");
        }
        prev = text.len();
        print!("\r{text}");
        io::stdout().flush().unwrap();
    };
    // terminal setup
    let stdin = 0;
    let termios = Termios::from_fd(stdin).unwrap();
    let mut new_termios = termios.clone();
    new_termios.c_lflag &= !(ICANON | ECHO);
    tcsetattr(stdin, TCSANOW, &mut new_termios).unwrap();
    let stdout = io::stdout();
    let mut reader = io::stdin();
    let mut input_buffer = [0;1];
    echo("Tap any key to the beat, or press q or Esc to quit...");
    // ringbuffer to store microseconds since the previous keypress
    let mut ringbuffer: AllocRingBuffer<u128> = AllocRingBuffer::new(samples);
    // user input loop
    let mut last: Option<Instant> = None;
    loop {
        stdout.lock().flush().unwrap();
        reader.read_exact(&mut input_buffer).unwrap();
        // echo(format!("You have hit: {:?}", input_buffer).as_str());
        match input_buffer[0] {
            113 | 81 | 27 => { // q = 113, Q = 81, Esc = 27
                println!();
                tcsetattr(stdin, TCSANOW, & termios).unwrap(); // reset the stdin to original termios data
                return;
            },
            _ => {
                match last {
                    None => {
                        echo("Keep going...");
                    },
                    Some(last) => {
                        let since_last_us: u128 = last.elapsed().as_micros();
                        ringbuffer.enqueue(since_last_us);
                        echo(&output(&ringbuffer));
                    },
                }
                last = Some(Instant::now());
            }
        }
    }
}
