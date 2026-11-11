// [LAYER: UI]
import fs from "node:fs";

const [input = "docs/COMMISSION-13-RESULTS.json", outputDirectory = "docs"] = process.argv.slice(2);
const report = JSON.parse(fs.readFileSync(input, "utf8"));
if (report.synthetic_only !== true) throw new Error("Commission 13 artifacts must remain marked synthetic_only");

const write = (name, value) => fs.writeFileSync(
  `${outputDirectory}/${name}`,
  `${JSON.stringify(value, null, 2)}\n`,
);

write("COMMISSION-13-EXECUTION-TRACE.json", {
  commission: report.commission,
  seed: report.seed,
  synthetic_only: report.synthetic_only,
  scope: "Provider attempts only; request payloads and prompts are not recorded.",
  attempts: report.provider_execution_trace,
});
write("COMMISSION-13-SATURATION-CURVES.json", {
  commission: report.commission,
  seed: report.seed,
  synthetic_only: report.synthetic_only,
  predeclared_slos: {
    p95_latency_ms: report.predeclared_latency_slo_p95_ms,
    error_rate_percent: report.predeclared_error_rate_slo_percent,
    utilization_ceiling_percent: report.predeclared_utilization_ceiling_percent,
  },
  points: report.saturation_curves,
});
