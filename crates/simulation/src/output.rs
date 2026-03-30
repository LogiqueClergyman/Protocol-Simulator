use crate::bootstrap::SimulationResults;
use crate::domain::validator::metrics::ValidatorListeners;
use crate::domain::validator::metrics::global::ValidatorGlobalMetrics;
use crate::domain::validator::metrics::survival::SimulationOutcome;
use crate::metrics::recorder::MetricsRecorder;
use std::io::Write;

pub trait ResultPrinter {
    fn print(&self, results: SimulationResults, sample_every: usize, output_path: Option<&str>);
}

pub struct ValidatorResultPrinter;

impl ResultPrinter for ValidatorResultPrinter {
    fn print(&self, results: SimulationResults, sample_every: usize, output_path: Option<&str>) {
        let recorder = results
            .records
            .downcast::<MetricsRecorder<ValidatorGlobalMetrics>>()
            .expect("Failed to downcast recorder");

        let listeners = results
            .listeners
            .downcast::<ValidatorListeners>()
            .expect("Failed to downcast listeners");

        // Terminal summary
        println!("Simulation finished with {} records", recorder.records.len());
        if let Some(last) = recorder.records.last() {
            println!("Final block:        {}", last.block);
            println!("Active validators:  {}", last.active_validators);
            println!("Total active stake: {:.2}", last.total_active_stake);
            println!("NC33:               {}", last.nc33);
            println!("NC50:               {}", last.nc50);
        }
        println!("\nSurvival metrics: {:#?}", listeners.survival.outcome);

        // HTML report
        let html_path = output_path.unwrap_or("simulation_report.html");
        match write_html_report(
            html_path,
            &recorder.records,
            &listeners.survival.outcome,
            sample_every,
        ) {
            Ok(rows) => println!("\n📊 Report written to '{}' ({} data points)", html_path, rows),
            Err(e)   => eprintln!("\n⚠️  Report export failed: {}", e),
        }
    }
}

fn write_html_report(
    path: &str,
    records: &[ValidatorGlobalMetrics],
    outcome: &SimulationOutcome,
    sample_every: usize,
) -> anyhow::Result<usize> {
    let sampled: Vec<&ValidatorGlobalMetrics> = records.iter().step_by(sample_every.max(1)).collect();
    let rows = sampled.len();

    let blocks: Vec<String>     = sampled.iter().map(|r| r.block.to_string()).collect();
    let nc33: Vec<String>       = sampled.iter().map(|r| r.nc33.to_string()).collect();
    let nc50: Vec<String>       = sampled.iter().map(|r| r.nc50.to_string()).collect();
    let validators: Vec<String> = sampled.iter().map(|r| r.active_validators.to_string()).collect();
    let stake: Vec<String>      = sampled.iter().map(|r| format!("{:.2}", r.total_active_stake)).collect();

    let html = format!(r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>Protocol Simulator — Results</title>
  <script src="https://cdn.jsdelivr.net/npm/chart.js@4"></script>
  <style>
    *, *::before, *::after {{ box-sizing: border-box; margin: 0; padding: 0; }}
    :root {{
      --bg: #0d1117; --surface: #161b22; --border: #30363d;
      --text: #e6edf3; --muted: #8b949e;
      --blue: #58a6ff; --green: #3fb950; --orange: #f0883e; --purple: #bc8cff;
    }}
    body {{ background: var(--bg); color: var(--text); font-family: -apple-system, 'Segoe UI', sans-serif; padding: 2rem; }}
    h1 {{ font-size: 1.5rem; font-weight: 700; margin-bottom: 0.25rem; }}
    .subtitle {{ color: var(--muted); font-size: 0.9rem; margin-bottom: 2rem; }}
    .stats {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 1rem; margin-bottom: 2rem; }}
    .stat {{ background: var(--surface); border: 1px solid var(--border); border-radius: 8px; padding: 1rem 1.25rem; }}
    .stat-label {{ font-size: 0.75rem; color: var(--muted); text-transform: uppercase; letter-spacing: 0.05em; }}
    .stat-value {{ font-size: 1.6rem; font-weight: 700; margin-top: 0.25rem; }}
    .stat-value.green {{ color: var(--green); }}
    .stat-value.orange {{ color: var(--orange); }}
    .stat-value.blue {{ color: var(--blue); }}
    .stat-value.purple {{ color: var(--purple); }}
    .grid {{ display: grid; grid-template-columns: 1fr 1fr; gap: 1.5rem; }}
    @media (max-width: 900px) {{ .grid {{ grid-template-columns: 1fr; }} }}
    .chart-card {{ background: var(--surface); border: 1px solid var(--border); border-radius: 10px; padding: 1.25rem; }}
    .chart-card h2 {{ font-size: 0.95rem; font-weight: 600; margin-bottom: 1rem; color: var(--muted); }}
    canvas {{ max-height: 260px; }}
    .events {{ background: var(--surface); border: 1px solid var(--border); border-radius: 10px; padding: 1.25rem; margin-top: 1.5rem; }}
    .events h2 {{ font-size: 0.95rem; font-weight: 600; color: var(--muted); margin-bottom: 0.75rem; }}
    .event-row {{ display: flex; justify-content: space-between; padding: 0.4rem 0; border-bottom: 1px solid var(--border); font-size: 0.85rem; }}
    .event-row:last-child {{ border-bottom: none; }}
    .none {{ color: var(--muted); font-style: italic; }}
  </style>
</head>
<body>
  <h1>Protocol Simulator — Validator Domain</h1>
  <p class="subtitle">{total_ticks} blocks simulated &nbsp;&middot;&nbsp; sampled every {sample_every} blocks &nbsp;&middot;&nbsp; {rows} data points</p>

  <div class="stats">
    <div class="stat"><div class="stat-label">Final Active Validators</div><div class="stat-value green">{final_validators}</div></div>
    <div class="stat"><div class="stat-label">Final NC33</div><div class="stat-value blue">{final_nc33}</div></div>
    <div class="stat"><div class="stat-label">Final NC50</div><div class="stat-value purple">{final_nc50}</div></div>
    <div class="stat"><div class="stat-label">Min NC33 (worst)</div><div class="stat-value orange">{min_nc33}</div></div>
    <div class="stat"><div class="stat-label">First Exit (block)</div><div class="stat-value orange">{first_exit}</div></div>
    <div class="stat"><div class="stat-label">Collapsed</div><div class="stat-value {collapse_color}">{collapsed}</div></div>
  </div>

  <div class="grid">
    <div class="chart-card">
      <h2>Nakamoto Coefficient over Time</h2>
      <canvas id="ncChart"></canvas>
    </div>
    <div class="chart-card">
      <h2>Active Validators over Time</h2>
      <canvas id="valChart"></canvas>
    </div>
    <div class="chart-card">
      <h2>Total Active Stake over Time</h2>
      <canvas id="stakeChart"></canvas>
    </div>
    <div class="chart-card">
      <h2>NC33 vs Active Validators (scatter)</h2>
      <canvas id="scatterChart"></canvas>
    </div>
  </div>

  <div class="events">
    <h2>Key Events</h2>
    <div class="event-row"><span>First validator exit</span><span>{first_exit_val}</span></div>
    <div class="event-row"><span>NC33 breach block</span><span>{nc33_breach}</span></div>
    <div class="event-row"><span>NC50 breach block</span><span>{nc50_breach}</span></div>
    <div class="event-row"><span>Protocol collapse block</span><span>{collapse_block}</span></div>
  </div>

<script>
const labels = [{blocks}];
const nc33d  = [{nc33}];
const nc50d  = [{nc50}];
const vals   = [{validators}];
const stake  = [{stake}];

const defaults = {{
  responsive: true,
  animation: false,
  plugins: {{ legend: {{ labels: {{ color: '#8b949e', font: {{ size: 11 }} }} }} }},
  scales: {{
    x: {{ ticks: {{ color: '#8b949e', maxTicksLimit: 8 }}, grid: {{ color: '#21262d' }} }},
    y: {{ ticks: {{ color: '#8b949e' }},               grid: {{ color: '#21262d' }} }},
  }},
}};

new Chart(document.getElementById('ncChart'), {{
  type: 'line',
  data: {{ labels, datasets: [
    {{ label: 'NC33', data: nc33d, borderColor: '#58a6ff', backgroundColor: '#58a6ff18', tension: 0.3, pointRadius: 0, fill: true }},
    {{ label: 'NC50', data: nc50d, borderColor: '#bc8cff', backgroundColor: '#bc8cff18', tension: 0.3, pointRadius: 0, fill: true }},
  ]}},
  options: defaults,
}});

new Chart(document.getElementById('valChart'), {{
  type: 'line',
  data: {{ labels, datasets: [
    {{ label: 'Active Validators', data: vals, borderColor: '#3fb950', backgroundColor: '#3fb95018', tension: 0.3, pointRadius: 0, fill: true }},
  ]}},
  options: defaults,
}});

new Chart(document.getElementById('stakeChart'), {{
  type: 'line',
  data: {{ labels, datasets: [
    {{ label: 'Total Stake', data: stake, borderColor: '#f0883e', backgroundColor: '#f0883e18', tension: 0.3, pointRadius: 0, fill: true }},
  ]}},
  options: defaults,
}});

new Chart(document.getElementById('scatterChart'), {{
  type: 'scatter',
  data: {{ datasets: [{{
    label: 'NC33 vs Validators',
    data: vals.map((v, i) => ({{ x: v, y: nc33d[i] }})),
    backgroundColor: '#58a6ff44',
    pointRadius: 2,
  }}]}},
  options: {{ ...defaults,
    scales: {{
      x: {{ ...defaults.scales.x, title: {{ display: true, text: 'Active Validators', color: '#8b949e' }} }},
      y: {{ ...defaults.scales.y, title: {{ display: true, text: 'NC33',              color: '#8b949e' }} }},
    }}
  }},
}});
</script>
</body>
</html>"#,
        total_ticks       = records.last().map(|r| r.block).unwrap_or(0),
        sample_every      = sample_every,
        rows              = rows,
        final_validators  = records.last().map(|r| r.active_validators).unwrap_or(0),
        final_nc33        = records.last().map(|r| r.nc33).unwrap_or(0),
        final_nc50        = records.last().map(|r| r.nc50).unwrap_or(0),
        min_nc33          = outcome.min_nc33,
        first_exit        = outcome.time_to_first_exit.map(|b| b.to_string()).unwrap_or_else(|| "none".into()),
        collapsed         = if outcome.time_to_collapse.is_some() { "YES" } else { "No" },
        collapse_color    = if outcome.time_to_collapse.is_some() { "orange" } else { "green" },
        first_exit_val    = outcome.time_to_first_exit.map(|b| b.to_string()).unwrap_or_else(|| "—".into()),
        nc33_breach       = outcome.time_to_nc33_breach.map(|b| b.to_string()).unwrap_or_else(|| "—".into()),
        nc50_breach       = outcome.time_to_nc50_breach.map(|b| b.to_string()).unwrap_or_else(|| "—".into()),
        collapse_block    = outcome.time_to_collapse.map(|b| b.to_string()).unwrap_or_else(|| "never".into()),
        blocks            = blocks.join(","),
        nc33              = nc33.join(","),
        nc50              = nc50.join(","),
        validators        = validators.join(","),
        stake             = stake.join(","),
    );

    let file = std::fs::File::create(path)?;
    let mut writer = std::io::BufWriter::new(file);
    writer.write_all(html.as_bytes())?;
    writer.flush()?;
    Ok(rows)
}

pub fn get_printer(domain: &str) -> Box<dyn ResultPrinter> {
    match domain {
        "validator" => Box::new(ValidatorResultPrinter),
        _ => panic!("Unknown domain: {}", domain),
    }
}
