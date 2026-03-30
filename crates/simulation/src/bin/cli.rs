use simulation::{bootstrap_from_file, output::get_printer};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    let config_path = args.iter()
        .find(|a| !a.starts_with("--") && !a.ends_with("simulation.exe") && !a.ends_with("simulation"))
        .cloned()
        .unwrap_or_else(|| "configs/example_composite.json".to_string());

    let sample_every: usize = args.windows(2)
        .find(|w| w[0] == "--sample")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(1000);

    let output_csv: Option<String> = args.windows(2)
        .find(|w| w[0] == "--output")
        .map(|w| w[1].clone());

    println!("Loading config: {}", config_path);
    println!("Sample every:   {} blocks", sample_every);
    println!("CSV output:     {}", output_csv.as_deref().unwrap_or("simulation_output.csv"));
    println!();

    let runner = bootstrap_from_file(&config_path)?;
    let results = runner.run()?;

    println!("\nSimulation completed for domain: {}\n", results.domain);

    let printer = get_printer(&results.domain);
    printer.print(results, sample_every, output_csv.as_deref());

    Ok(())
}
