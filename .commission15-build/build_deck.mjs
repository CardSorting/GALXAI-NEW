// [LAYER: UI]
import fs from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { Presentation, PresentationFile } from "@oai/artifact-tool";

const workspaceDir = "/Users/bozoegg/Desktop/GALXAI";
const skillDir = "/Users/bozoegg/.codex/plugins/cache/openai-primary-runtime/presentations/26.909.11814/skills/presentations";
const tempDir = path.join(workspaceDir, ".commission15-build");
const candidatePath = path.join(tempDir, "selective-capacity-candidate.pptx");
const finalPath = path.join(workspaceDir, "deliverables", "THE-ZENITH-Selective-Capacity-Report.pptx");
const runtimePython = "/Users/bozoegg/.cache/codex-runtimes/codex-primary-runtime/dependencies/python/bin/python3.12";
const { resolvePresentationFont, applyPresentationChartFont, finalizePresentation } = await import(
  pathToFileURL(path.join(skillDir, "container_tools/artifact_tool_utils.mjs")).href,
);

const FONT = "Helvetica Neue";
const C = {
  ink: "#101B2A",
  ink2: "#19283B",
  paper: "#F4F1E9",
  white: "#FFFFFF",
  teal: "#57D2C2",
  tealDark: "#117A77",
  orange: "#F3A65E",
  coral: "#F17467",
  steel: "#9EADBF",
  pale: "#D8E0E8",
  muted: "#536174",
  line: "#C9D2DC",
  green: "#5EC59C",
};

const c13 = JSON.parse(await fs.readFile(path.join(workspaceDir, "docs/COMMISSION-13-RESULTS.json"), "utf8"));
const saturation = JSON.parse(await fs.readFile(path.join(workspaceDir, "docs/COMMISSION-13-SATURATION-CURVES.json"), "utf8"));
const c12 = JSON.parse(await fs.readFile(path.join(workspaceDir, "docs/COMMISSION-12-RESULTS.json"), "utf8"));
const mainCase = c13.constant_demand.find(x => x.name === "repetitive_vs_cold_unique" && x.capacity_profile === "provider_limited");
const c13ByName = Object.fromEntries(mainCase.runs.map(r => [r.configuration, r]));
const direct = c13ByName.A_direct_execution;
const full = c13ByName.E_full_galx_reference;
const selective = c13ByName.F_selective_galx_with_bypass;
const directProviderResource = direct.resources.find(x => x.resource === "provider");
const selectiveProviderResource = selective.resources.find(x => x.resource === "provider");
const c12Repeat = c12.scenarios.find(x => x.name === "highly_repetitive");
const c12Concurrent = c12.scenarios.find(x => x.name === "concurrent_duplicate_requests");
const c12RepeatDirect = c12Repeat.runs.find(x => x.configuration === "A_direct_execution");
const c12RepeatPair = c12Repeat.runs.find(x => x.configuration === "D_joyride_plus_single_flight");
const c12ConcurrentDirect = c12Concurrent.runs.find(x => x.configuration === "A_direct_execution");
const c12ConcurrentPair = c12Concurrent.runs.find(x => x.configuration === "D_joyride_plus_single_flight");
const saturationPoints = saturation.points.filter(x => x.capacity_profile === "provider_limited" && x.workload === "Workload B (Highly Repetitive)");
const directCurve = saturationPoints.filter(x => x.configuration === "A_direct_execution").sort((a, b) => a.offered_target_rps - b.offered_target_rps);
const selectiveCurve = saturationPoints.filter(x => x.configuration === "F_selective_galx_with_bypass").sort((a, b) => a.offered_target_rps - b.offered_target_rps);
const configs = [
  ["Direct", "A_direct_execution"],
  ["JoyRide", "B_joyride_only"],
  ["Single-flight", "C_single_flight_only"],
  ["Pair", "D_joyride_plus_single_flight"],
  ["Full GALX", "E_full_galx_reference"],
  ["Selective", "F_selective_galx_with_bypass"],
];
const allSweepPoints = saturation.points;
const passCounts = configs.map(([label, key]) => ({
  label,
  pass: allSweepPoints.filter(x => x.configuration === key && x.passes_predeclared_slo).length,
}));
const totalSweepPass = allSweepPoints.filter(x => x.passes_predeclared_slo).length;
const providerEstDirect = directCurve[0].estimated_max_sustainable_useful_rps;
const providerEstSelective = Math.max(...selectiveCurve.map(x => x.estimated_max_sustainable_useful_rps));

const presentation = Presentation.create({ slideSize: { width: 1280, height: 720 } });

function rect(slide, x, y, w, h, fill, lineFill = fill, lineWidth = 0, geometry = "rect") {
  return slide.shapes.add({
    geometry,
    position: { left: x, top: y, width: w, height: h },
    fill,
    line: { style: "solid", fill: lineFill, width: lineWidth },
  });
}

function text(slide, value, x, y, w, h, opts = {}) {
  const shape = slide.shapes.add({
    geometry: "textbox",
    position: { left: x, top: y, width: w, height: h },
    fill: "none",
    line: { fill: "none", width: 0 },
  });
  shape.text = value;
  shape.text.style = {
    typeface: FONT,
    fontSize: opts.size ?? 22,
    color: opts.color ?? C.ink,
    bold: opts.bold ?? false,
    alignment: opts.align ?? "left",
    verticalAlignment: opts.valign ?? "middle",
    autoFit: opts.autoFit ?? "shrinkText",
    italic: opts.italic ?? false,
  };
  return shape;
}

function note(slide, content) {
  slide.speakerNotes.textFrame.setText(content);
}

function newSlide(background = C.paper) {
  const slide = presentation.slides.add();
  slide.background.fill = background;
  return slide;
}

function heading(slide, title, eyebrow = "THE ZENITH / SELECTIVE CAPACITY", dark = false) {
  text(slide, eyebrow, 64, 36, 740, 26, { size: 15, bold: true, color: dark ? C.teal : C.tealDark });
  text(slide, title, 64, 72, 1152, 64, { size: 38, bold: true, color: dark ? C.white : C.ink });
}

function table(slide, values, x, y, w, h, columnTracks, options = {}) {
  const t = slide.tables.add({
    rows: values.length,
    columns: values[0].length,
    left: x,
    top: y,
    width: w,
    height: h,
    columnTracks,
    values,
  });
  t.styleOptions = { headerRow: false, bandedRows: false, bandedColumns: false };
  t.borders.assign({ style: "solid", fill: options.border ?? C.line, width: 0.7 });
  for (let r = 0; r < values.length; r++) {
    for (let c = 0; c < values[r].length; c++) {
      const cell = t.getCell(r, c);
      cell.fill = r === 0 ? (options.headerFill ?? C.ink2) : (r % 2 === 0 ? (options.altFill ?? C.white) : (options.bodyFill ?? C.paper));
      cell.text.style = {
        typeface: FONT,
        fontSize: r === 0 ? (options.headerSize ?? 17) : (options.bodySize ?? 16),
        bold: r === 0 || (options.boldFirstColumn && c === 0),
        color: r === 0 ? C.white : (options.bodyColor ?? C.ink),
        autoFit: "shrinkText",
      };
    }
  }
  return t;
}

function connector(slide, from, to, color = C.tealDark) {
  slide.shapes.connect(from, to, {
    kind: "straight",
    fromSide: "right",
    toSide: "left",
    line: { style: "solid", fill: color, width: 2 },
    tail: { type: "triangle", width: "sm", length: "sm" },
  });
}

// 1. Cover
{
  const s = newSlide(C.ink);
  rect(s, 64, 82, 7, 194, C.teal);
  text(s, "THE ZENITH", 96, 78, 850, 56, { size: 22, bold: true, color: C.teal });
  text(s, "Useful work moved\nto the bottleneck", 96, 145, 1060, 170, { size: 58, bold: true, color: C.white });
  rect(s, 96, 360, 460, 2, C.orange);
  text(s, "Selective reuse and capacity reassignment", 96, 384, 820, 42, { size: 24, color: C.pale });
  text(s, "GALXAI  /  Evidence from Commissions 7–14", 96, 602, 1060, 30, { size: 17, color: C.steel });
  note(s, "This deck reframes the research around the measured cross-population result: in a deterministic provider-limited simulation, selective reuse coincided with more cold unique competing requests completing. All numerical efficacy and capacity results are synthetic. Commission 13 has a declared 60-second metadata window but an 85-second accounting horizon for this case. No production throughput or invoice reduction was measured.");
}

// 2. Central finding
{
  const s = newSlide(C.ink2);
  heading(s, "The central result is more work for a different request group", "RESEARCH FINDING", true);
  text(s, "7", 82, 202, 210, 118, { size: 88, bold: true, color: C.coral, align: "center" });
  text(s, "39", 394, 202, 250, 118, { size: 88, bold: true, color: C.teal, align: "center" });
  text(s, "cold unique competitors complete", 72, 326, 570, 38, { size: 23, color: C.white, align: "center" });
  text(s, "Direct", 82, 374, 210, 28, { size: 18, color: C.pale, align: "center" });
  text(s, "Selective reuse", 394, 374, 250, 28, { size: 18, color: C.pale, align: "center" });
  rect(s, 696, 194, 2, 306, "#46566B");
  text(s, "15", 748, 222, 194, 84, { size: 62, bold: true, color: C.white, align: "center" });
  text(s, "versus", 944, 247, 105, 36, { size: 20, color: C.pale, align: "center" });
  text(s, "79", 1044, 222, 174, 84, { size: 62, bold: true, color: C.teal, align: "center" });
  text(s, "total logical requests complete out of 80", 744, 324, 464, 38, { size: 20, color: C.white, align: "center" });
  text(s, "Same matched synthetic workload. The request group receiving reuse was repetitive. The additional completions were cold and unique.", 748, 394, 460, 104, { size: 19, color: C.pale, align: "center" });
  text(s, "The run missed its service gates.", 64, 588, 1110, 34, { size: 20, bold: true, color: C.orange, align: "center" });
  note(s, "Source: docs/COMMISSION-13-RESULTS.json, constant_demand row repetitive_vs_cold_unique, provider_limited profile, seed 42. Direct completed 8 of 40 target requests and 7 of 40 cold competitors. Selective completed 40 and 39. These are logical completions, not provider attempts. The 32 additional competitor completions are not a relative percentage claim. The run missed latency, combined failure/deadline, and utilization limits.");
}

// 3. Two forms of duplicate work
{
  const s = newSlide(C.paper);
  heading(s, "Reuse and single-flight stop different duplicate patterns");
  rect(s, 64, 172, 2, 394, C.line);
  text(s, "COMPLETED RESULT REUSE", 92, 178, 480, 26, { size: 16, bold: true, color: C.tealDark });
  text(s, "JoyRide", 92, 220, 440, 58, { size: 42, bold: true, color: C.ink });
  text(s, "A valid prior result serves a later request without another provider execution.", 92, 292, 450, 82, { size: 22, color: C.muted });
  text(s, "Commission 12 model", 92, 402, 420, 26, { size: 16, bold: true, color: C.muted });
  text(s, `${c12RepeatDirect.provider_requests_started} to ${c12RepeatPair.provider_requests_started}`, 92, 438, 360, 62, { size: 44, bold: true, color: C.tealDark });
  text(s, "provider attempts started for 100 repetitive requests", 92, 506, 458, 40, { size: 17, color: C.muted });
  text(s, "OVERLAPPING IDENTICAL MISSES", 650, 178, 560, 26, { size: 16, bold: true, color: C.orange });
  text(s, "Single-flight", 650, 220, 510, 58, { size: 42, bold: true, color: C.ink });
  text(s, "One leader executes. Concurrent requests with the same key wait for its result.", 650, 292, 520, 82, { size: 22, color: C.muted });
  text(s, "Commission 12 concurrent duplicate model", 650, 402, 540, 26, { size: 16, bold: true, color: C.muted });
  text(s, `${c12ConcurrentDirect.provider_requests_started} to ${c12ConcurrentPair.provider_requests_started}`, 650, 438, 360, 62, { size: 44, bold: true, color: C.tealDark });
  text(s, "provider attempts started for 100 concurrent duplicates", 650, 506, 520, 40, { size: 17, color: C.muted });
  text(s, "Both queue comparisons are simulated. Direct starts are limited by the modeled queue and cancellations.", 64, 620, 1130, 34, { size: 17, color: C.muted });
  note(s, `Sources: docs/COMMISSION-12-RESULTS.json and docs/COMMISSION-12-PROVIDER-EXECUTION-VALIDATION.md. In the repetitive scenario, direct started ${c12RepeatDirect.provider_requests_started} attempts and the JoyRide plus single-flight pair started ${c12RepeatPair.provider_requests_started}, with estimated p95 ${c12RepeatDirect.estimated_end_to_end_p95_ms} ms versus ${c12RepeatPair.estimated_end_to_end_p95_ms} ms. In concurrent duplicates, starts were ${c12ConcurrentDirect.provider_requests_started} versus ${c12ConcurrentPair.provider_requests_started}, with estimated p95 ${c12ConcurrentDirect.estimated_end_to_end_p95_ms} ms versus ${c12ConcurrentPair.estimated_end_to_end_p95_ms} ms. These are synthetic scheduler results. Commission 13's sequential repeated target does not gain further provider reduction from adding single-flight.`);
}

// 4. Central experiment design
{
  const s = newSlide(C.white);
  heading(s, "One shared provider pool connected the two workloads");
  const a = rect(s, 64, 206, 340, 122, "#D8EEE9", "#D8EEE9", 0, "roundRect");
  const b = rect(s, 64, 414, 340, 122, "#F8E6D2", "#F8E6D2", 0, "roundRect");
  const c = rect(s, 848, 270, 350, 206, C.ink2, C.ink2, 0, "roundRect");
  text(s, "40 repetitive targets", 84, 222, 300, 40, { size: 26, bold: true, color: C.ink, align: "center" });
  text(s, "0.5 requests/s · reuse eligible", 84, 270, 300, 34, { size: 17, color: C.muted, align: "center" });
  text(s, "40 cold unique competitors", 84, 430, 300, 40, { size: 24, bold: true, color: C.ink, align: "center" });
  text(s, "0.5 requests/s · no reuse", 84, 478, 300, 34, { size: 17, color: C.muted, align: "center" });
  text(s, "Shared provider pool", 874, 318, 300, 40, { size: 25, bold: true, color: C.white, align: "center" });
  text(s, "2 concurrent slots", 874, 366, 300, 34, { size: 19, color: C.pale, align: "center" });
  text(s, "Both populations compete", 874, 414, 300, 30, { size: 17, color: C.teal, align: "center" });
  rect(s, 414, 266, 418, 3, C.tealDark);
  rect(s, 414, 474, 418, 3, C.orange);
  text(s, "Seed 42 · provider-limited synthetic profile", 64, 560, 1120, 28, { size: 17, color: C.muted, align: "center" });
  text(s, "Accounting horizon: 85 seconds; report metadata says 60 seconds.", 64, 598, 1120, 34, { size: 18, bold: true, color: C.coral, align: "center" });
  note(s, "Sources: docs/COMMISSION-13-RESULTS.json and docs/COMMISSION-13-PROFILE.json. The provider-limited profile has a primary pool concurrency of two. Each population contains 40 requests at 0.5 RPS. The arrival schedule spans through 79 seconds and the evaluator adds the 6-second deadline, yielding an 85-second capacity accounting window. The report metadata declares 60,000 ms. Treat the mismatch as an artifact limitation. The direct and optimized configurations use the same matched schedule and effective horizon.");
}

// 5. Main matched result
{
  const s = newSlide(C.ink2);
  heading(s, "Selective keeps Full GALX completions in the capacity case", "COMMISSION 13 / SEED 42", true);
  const values = [
    ["Measure", "Direct", "Full GALX", "Selective"],
    ["Target completed", "8 / 40", "40 / 40", "40 / 40"],
    ["Cold competitors completed", "7 / 40", "39 / 40", "39 / 40"],
    ["Total completed", "15 / 80", "79 / 80", "79 / 80"],
    ["Provider attempts started", "71", "68", "68"],
    ["Request p95", "6,000 ms", "5,142 ms", "5,110 ms"],
    ["Modeled GALX charge", "$0", "$0.006160", "$0.003080"],
  ];
  table(s, values, 64, 166, 1152, 374, [{ mode: "fr", value: 1.45 }, { mode: "fr", value: 0.85 }, { mode: "fr", value: 0.95 }, { mode: "fr", value: 0.95 }], { headerFill: "#263A52", bodyFill: C.ink2, altFill: "#22334A", bodyColor: C.white, border: "#506178", bodySize: 19, headerSize: 18, boldFirstColumn: true });
  text(s, "32 more cold unique completions than Direct", 64, 570, 730, 46, { size: 26, bold: true, color: C.teal });
  text(s, "Modeled charge, not an invoice", 812, 576, 390, 34, { size: 18, color: C.pale, align: "right" });
  note(s, "Source: docs/COMMISSION-13-RESULTS.json, constant_demand[repetitive_vs_cold_unique, provider_limited], seed 42. Direct, full, and selective rows share the same 40 target plus 40 competitor workload. Selective and Full complete the same 79 logical requests. Selective's GALX cost is half the modeled Full GALX cost because cold competitors bypass optimization. Provider savings are equal at $0.076594 and total completions match. Model costs are not observed bills. The result misses all three service gates shown on slide 9.");
}

// 6. Balanced head-to-head counterexample
{
  const s = newSlide(C.paper);
  heading(s, "The same head to head matrix shows a workload where Full loses");
  text(s, "Commission 7. Same seed, 100 requests, Balanced cost profile.", 64, 142, 1050, 30, { size: 19, color: C.muted });
  const values = [
    ["Workload", "Direct cost", "Full GALX cost", "Full relative to Direct"],
    ["Highly repetitive", "301,083", "30,211", "about 270.9k lower"],
    ["High churn", "301,196", "302,512", "1,316 higher"],
  ];
  table(s, values, 64, 206, 1152, 218, [{ mode: "fr", value: 1.25 }, { mode: "fr", value: 0.9 }, { mode: "fr", value: 0.95 }, { mode: "fr", value: 1.2 }], { bodySize: 22, headerSize: 18, boldFirstColumn: true });
  text(s, "Full wins when requests repeat.", 64, 470, 500, 52, { size: 26, bold: true, color: C.tealDark });
  text(s, "Direct wins when keys churn.", 650, 470, 500, 52, { size: 26, bold: true, color: C.coral });
  text(s, "The matrix reports both outcomes under the same protocol. This is a transparent counterexample, not a statistical test for bias.", 64, 568, 1120, 54, { size: 19, color: C.muted });
  note(s, "Source: docs/COMMISSION-7-RESEARCH-FINDINGS.md, seed 42, 100 requests, Balanced cost profile. In Workload B, Full GALX cost 30,211 versus Direct 301,083. In Workload H, high churn, Full GALX cost 302,512 versus Direct 301,196, a 1,316 synthetic-unit penalty, about 0.44% of Direct cost. These are synthetic accounting units, not dollars. Commission 9 independently reports Direct as best on high churn, with Full GALX net savings of negative 206.1 synthetic units under its later coefficients. The paired Commission 7 rows demonstrate workload dependence but do not establish absence of all selection bias or statistical variability.");
}

// 7. Selective cost effect
{
  const s = newSlide(C.white);
  heading(s, "Selective bypass halves modeled overhead without losing completions");
  text(s, "SAME CAPACITY CASE", 64, 178, 360, 26, { size: 16, bold: true, color: C.muted });
  text(s, "79", 64, 220, 220, 80, { size: 62, bold: true, color: C.tealDark });
  text(s, "Full completions", 64, 304, 332, 34, { size: 19, color: C.muted });
  text(s, "79", 458, 220, 220, 80, { size: 62, bold: true, color: C.tealDark });
  text(s, "Selective completions", 458, 304, 360, 34, { size: 19, color: C.muted });
  rect(s, 852, 188, 2, 250, C.line);
  text(s, "$0.006160", 900, 222, 290, 56, { size: 39, bold: true, color: C.ink });
  text(s, "Full GALX modeled charge", 900, 284, 300, 30, { size: 17, color: C.muted });
  text(s, "$0.003080", 900, 328, 290, 56, { size: 39, bold: true, color: C.tealDark });
  text(s, "Selective modeled charge", 900, 390, 300, 30, { size: 17, color: C.muted });
  rect(s, 64, 478, 1120, 2, C.line);
  text(s, "Cold unique competitors bypassed optimization. Provider savings and useful completions stayed equal in this row.", 64, 520, 1120, 62, { size: 22, bold: true, color: C.ink });
  note(s, "Source: docs/COMMISSION-13-RESULTS.json. In the provider-limited repetitive versus cold unique case, Full and Selective both complete 79 requests and both record 32 additional cold competitor completions over Direct. Provider savings are both $0.076594, modeled capacity value is both $0.064, and provider slot-time metrics match. `galx_cost_usd` is $0.006160 for Full and $0.003080 for Selective. Selective routes the cold unique competitor workload directly. The monetary outputs are synthetic model values.");
}

// 8. Capacity flow
{
  const s = newSlide(C.ink);
  heading(s, "The model assigns released provider time to cold requests", "MODELED CAPACITY FLOW", true);
  text(s, "134,269 ms", 64, 182, 360, 56, { size: 42, bold: true, color: C.white });
  text(s, "Direct redundant slot-time", 64, 240, 390, 30, { size: 18, color: C.pale });
  text(s, "17,271 ms", 448, 182, 360, 56, { size: 42, bold: true, color: C.teal });
  text(s, "Selective redundant slot-time", 448, 240, 390, 30, { size: 18, color: C.pale });
  text(s, "80,595.4", 64, 336, 350, 54, { size: 42, bold: true, color: C.teal });
  text(s, "slot-ms attributed as released", 64, 392, 360, 28, { size: 18, color: C.pale });
  text(s, "68,666.4", 464, 336, 340, 54, { size: 42, bold: true, color: C.white });
  text(s, "slot-ms assigned to extra useful work", 464, 392, 420, 28, { size: 18, color: C.pale });
  rect(s, 64, 456, 1120, 2, "#53657A");
  text(s, "+32 cold competitor completions", 64, 486, 620, 48, { size: 26, bold: true, color: C.teal });
  text(s, "10,263 slot-ms is the ledger's unused-headroom field. The 11,929 difference between released and reassigned is a separate arithmetic residual.", 64, 552, 1120, 56, { size: 17, color: C.pale });
  note(s, "Source: docs/COMMISSION-13-RESULTS.json, saved machine ledger. The direct and optimized rows run against a synthetic two-slot provider pool. Machine ledger values: capacity_released_vs_direct 80,595.4 slot-ms, additional_useful_work_consumption 68,666.4 slot-ms, unused_headroom 10,263 slot-ms. Released minus reassigned is 11,929.0, which is not the ledger's unused_headroom field. All figures are modeled attribution, not a real vendor reservation or meter. The prose report's alternative pair appears on slide 17.");
}

// 9. Acceptance gates
{
  const s = newSlide(C.paper);
  heading(s, "More completions did not meet the service gates");
  const gateRows = [
    ["p95 latency", "5,110 ms", "Limit 3,000 ms", C.coral],
    ["Failure or deadline", "1 / 80 = 1.25%", "Limit 1%", C.coral],
    ["Provider utilization", "93.96%", "Limit 85%", C.coral],
  ];
  gateRows.forEach((row, i) => {
    const y = 184 + i * 116;
    text(s, row[0], 64, y, 350, 32, { size: 22, bold: true, color: C.ink });
    text(s, row[1], 430, y - 3, 370, 44, { size: 30, bold: true, color: row[3] });
    text(s, row[2], 840, y, 342, 36, { size: 20, color: C.muted, align: "right" });
    if (i < 2) rect(s, 64, y + 78, 1118, 1, C.line);
  });
  rect(s, 64, 548, 1118, 2, C.line);
  text(s, "The 79 completions are a simulation finding, not accepted production throughput.", 64, 580, 1120, 44, { size: 23, bold: true, color: C.ink });
  note(s, "Sources: docs/COMMISSION-13-RESULTS.json and predeclared gate fields. The selective row reports p95 5,110 ms and provider utilization 93.9629%. The simulator counts one failure-or-deadline among 80 logical requests, 1.25%. The gates are p95 at most 3,000 ms, error rate at most 1%, utilization at most 85%. The benchmark metadata declares 60 seconds, but this row's request schedule and deadline yield an 85-second accounting horizon.");
}

// 10. Offered load curve
{
  const s = newSlide(C.white);
  heading(s, "Selective improves the curve, but passes one of five load points");
  text(s, "Provider limited, highly repetitive profile. Each point must pass latency, error, and utilization gates.", 64, 142, 1100, 30, { size: 17, color: C.muted });
  const chart = s.charts.add("line", {
    position: { left: 50, top: 178, width: 850, height: 420 },
    categories: directCurve.map(x => String(x.offered_target_rps)),
    series: [
      { name: "Direct p95", values: directCurve.map(x => x.request_latency_p95_ms), line: { style: "solid", fill: C.coral, width: 3 }, marker: { symbol: "circle", size: 7 } },
      { name: "Selective p95", values: selectiveCurve.map(x => x.request_latency_p95_ms), line: { style: "solid", fill: C.tealDark, width: 3 }, marker: { symbol: "circle", size: 7 } },
      { name: "3,000 ms limit", values: directCurve.map(() => 3000), line: { style: "dashed", fill: C.orange, width: 2 } },
    ],
    hasLegend: true,
    legend: { position: "bottom", textStyle: { typeface: FONT, fontSize: 14, fill: C.ink } },
    chartFill: C.white,
    plotAreaFill: C.white,
    chartLine: { style: "solid", fill: C.white, width: 0 },
    plotAreaLine: { style: "solid", fill: C.white, width: 0 },
    xAxis: { title: { text: "Offered target RPS", textStyle: { typeface: FONT, fontSize: 15, fill: C.ink } }, textStyle: { typeface: FONT, fontSize: 14, fill: C.muted }, majorGridlines: null },
    yAxis: { title: { text: "p95 latency (ms)", textStyle: { typeface: FONT, fontSize: 15, fill: C.ink } }, min: 0, max: 6000, majorUnit: 1000, textStyle: { typeface: FONT, fontSize: 13, fill: C.muted }, majorGridlines: { style: "solid", fill: C.line, width: 1 } },
  });
  applyPresentationChartFont(chart, { fontFamily: FONT });
  text(s, "0 / 5", 958, 238, 250, 58, { size: 42, bold: true, color: C.coral, align: "center" });
  text(s, "Direct points pass all gates", 932, 296, 300, 32, { size: 17, color: C.muted, align: "center" });
  text(s, "1 / 5", 958, 370, 250, 58, { size: 42, bold: true, color: C.tealDark, align: "center" });
  text(s, "Selective points pass all gates", 932, 428, 300, 32, { size: 17, color: C.muted, align: "center" });
  text(s, `Rate estimates: ${providerEstDirect.toFixed(2)} direct and up to ${providerEstSelective.toFixed(2)} selective RPS`, 930, 498, 304, 70, { size: 17, bold: true, color: C.ink, align: "center" });
  note(s, "Source: docs/COMMISSION-13-SATURATION-CURVES.json, Workload B, provider_limited. All gate counts require p95 at most 3,000 ms, error at most 1%, and utilization at most 85%. Selective passes only the 2 RPS point. Values 2.3529 and 7.4419 RPS are profile-derived arithmetic estimates, not observed sustainable throughput. The plotted p95 curve is only one of the three gate dimensions.");
}

// 11. Full sweep outcomes
{
  const s = newSlide(C.ink);
  heading(s, "Direct passes more points than any optimized policy", "1,050 SATURATION POINTS", true);
  const labels = passCounts.map(x => x.label);
  const values = passCounts.map(x => x.pass);
  const chart = s.charts.add("bar", {
    position: { left: 46, top: 164, width: 850, height: 460 },
    categories: labels,
    series: [{ name: "Points passing all gates", values, fill: C.teal, points: values.map((_, idx) => ({ idx, fill: idx === 5 ? C.orange : (idx === 0 ? C.coral : C.teal) })) }],
    barOptions: { direction: "bar", grouping: "clustered", gapWidth: 55 },
    hasLegend: false,
    dataLabels: { showValue: true, position: "outEnd", textStyle: { typeface: FONT, fontSize: 16, fill: C.white, bold: true } },
    chartFill: C.ink,
    plotAreaFill: C.ink,
    chartLine: { style: "solid", fill: C.ink, width: 0 },
    plotAreaLine: { style: "solid", fill: C.ink, width: 0 },
    xAxis: { min: 0, max: 80, majorUnit: 20, textStyle: { typeface: FONT, fontSize: 14, fill: C.pale }, majorGridlines: { style: "solid", fill: "#3A4A5D", width: 1 } },
    yAxis: { textStyle: { typeface: FONT, fontSize: 15, fill: C.white }, line: { style: "solid", fill: "#506178", width: 1 } },
  });
  applyPresentationChartFont(chart, { fontFamily: FONT });
  text(s, `${totalSweepPass} / 1,050`, 952, 246, 255, 62, { size: 42, bold: true, color: C.orange, align: "center" });
  text(s, "points pass every gate", 932, 312, 292, 30, { size: 19, color: C.white, align: "center" });
  text(s, "Selective leads optimized policies at 61. Direct passes 69.", 924, 394, 312, 112, { size: 23, bold: true, color: C.pale, align: "center" });
  text(s, "Each configuration contributes 175 points.", 924, 542, 312, 38, { size: 17, color: C.pale, align: "center" });
  note(s, "Source: docs/COMMISSION-13-SATURATION-CURVES.json. Counts across 175 points per configuration: Direct 69, JoyRide 54, Single-flight 56, pair 57, Full GALX 44, Selective 61. Selective is the strongest optimized candidate by this point count. Direct passes more points overall. This counters a universal optimization claim.");
}

// 12. Resource displacement
{
  const s = newSlide(C.paper);
  heading(s, "Provider relief transfers only when another resource can serve it");
  text(s, "The central completion gain used a provider limited profile.", 64, 150, 1100, 34, { size: 21, bold: true, color: C.tealDark });
  const resources = [
    ["Provider", "Released slots can serve waiting requests"],
    ["CPU", "May bind after provider work falls"],
    ["Database", "Can cap useful throughput independently"],
    ["Network", "Payload transfer can remain limiting"],
    ["Memory", "Retained cache entries add pressure"],
    ["Storage", "CAS and buffering add operations"],
  ];
  resources.forEach((row, i) => {
    const y = 222 + i * 54;
    text(s, row[0], 90, y, 240, 34, { size: 21, bold: true, color: i === 0 ? C.tealDark : C.ink });
    rect(s, 342, y + 16, 42, 2, i === 0 ? C.tealDark : C.orange);
    text(s, row[1], 414, y, 760, 36, { size: 19, color: C.muted });
  });
  text(s, "Commission 13 modeled separate provider, CPU, database, network, memory and storage limits.", 64, 584, 1144, 38, { size: 17, color: C.muted });
  note(s, "Sources: docs/COMMISSION-13-PROFILE.json, docs/COMMISSION-13-SATURATION-CURVES.json, and docs/COMMISSION-13-CAPACITY-LIBERATION-MODEL.md. Seven synthetic profiles make different resources binding. Provider slot time is only one dimension. In some cases the post-optimization bottleneck changes. No conversion from fewer provider calls to application RPS is assumed.");
}

// 13. Adaptive policy limits
{
  const s = newSlide(C.ink2);
  heading(s, "Static workload maps often beat more complex selection", "POLICY EVIDENCE", true);
  text(s, "9 / 10", 72, 194, 300, 76, { size: 56, bold: true, color: C.orange });
  text(s, "Commission 10 workloads where static cost was lower than adaptive", 72, 276, 460, 96, { size: 22, color: C.white });
  rect(s, 604, 184, 2, 336, "#46566B");
  text(s, "HIGH CHURN", 660, 200, 470, 26, { size: 16, bold: true, color: C.teal });
  text(s, "Direct remained cheapest.", 660, 246, 500, 44, { size: 28, bold: true, color: C.white });
  text(s, "Predictive selection improved on other optimizers, yet still cost about 175 synthetic units more than Direct.", 660, 306, 510, 98, { size: 20, color: C.pale });
  text(s, "Transitions also take time. In one repetitive to uniform replay, detection took 20 requests and first adaptation 60.", 64, 548, 1120, 54, { size: 19, color: C.pale });
  note(s, "Sources: docs/COMMISSION-8-RESEARCH-FINDINGS.md and docs/COMMISSION-10-RESEARCH-FINDINGS.md. Commission 10 adaptive composition was cheaper than the prior static mapping on only one of ten workloads. On that uniform random case, both were more expensive than Direct. On high churn, Predictive Economic was about 175 units more expensive than Direct. Commission 8 transition classification and adaptation delays are model-attributed, not production policy measurements.");
}

// 14. Economic attribution
{
  const s = newSlide(C.white);
  heading(s, "Modeled savings came mainly from provider work");
  text(s, "COMMISSION 9 / MIXED", 64, 168, 390, 26, { size: 16, bold: true, color: C.tealDark });
  text(s, "100 to 26", 64, 208, 390, 52, { size: 40, bold: true, color: C.ink });
  text(s, "provider attempts, Direct to Full GALX", 64, 264, 480, 30, { size: 18, color: C.muted });
  text(s, "99.65%", 64, 318, 300, 48, { size: 34, bold: true, color: C.tealDark });
  text(s, "of modeled savings came from provider reduction", 64, 368, 480, 46, { size: 18, color: C.muted });
  rect(s, 598, 164, 2, 344, C.line);
  text(s, "DATABASE COSTS", 654, 168, 500, 26, { size: 16, bold: true, color: C.orange });
  text(s, "200 to 49", 654, 210, 310, 46, { size: 34, bold: true, color: C.ink });
  text(s, "operations in Commission 11", 654, 256, 400, 28, { size: 17, color: C.muted });
  text(s, "$105", 654, 306, 250, 50, { size: 38, bold: true, color: C.tealDark });
  text(s, "modeled DB bill reduction", 654, 356, 390, 30, { size: 17, color: C.muted });
  text(s, "~$37k", 902, 306, 270, 50, { size: 38, bold: true, color: C.orange });
  text(s, "assumption scaled non DB projection", 902, 356, 300, 44, { size: 17, color: C.muted });
  rect(s, 64, 530, 1120, 2, C.line);
  text(s, "Different cost profiles. No realized production savings. Commission 13 portfolio savings: $0.", 64, 566, 1120, 54, { size: 21, bold: true, color: C.ink });
  note(s, "Sources: docs/COMMISSION-9-RESEARCH-FINDINGS.md and docs/COMMISSION-11-ECONOMIC-ATTRIBUTION.md. In Commission 9 Mixed, Direct cost 1,005,042.30 and Full GALX 262,459.92 for 742,582.38 synthetic units of modeled savings. 99.65% of the modeled reduction came from fewer provider calls. In Commission 11, database operation counts fall 200 to 49, yet the assumed database bill reduction is only 0.2108%, $105.39. The roughly $36,966.90 modeled non database projection depends on assumed cost coefficients and spend mix. Commission 12 monthly projections use another profile. Commission 13 records $0 realized savings against the hypothetical envelope. Do not compare synthetic units or profiles as a single realized savings rate.");
}

// 15. Secondary mechanisms
{
  const s = newSlide(C.paper);
  heading(s, "Persistence and object reuse remain separate decisions");
  text(s, "BUFFERED WRITES", 64, 178, 470, 26, { size: 16, bold: true, color: C.tealDark });
  text(s, "50 to 1", 64, 220, 340, 62, { size: 46, bold: true, color: C.ink });
  text(s, "Commission 7 writes coalesced in a repeated key workload", 64, 288, 468, 56, { size: 19, color: C.muted });
  text(s, "But buffering exposes recent writes until flush. Durability needs its own proof.", 64, 376, 470, 78, { size: 19, color: C.muted });
  rect(s, 608, 176, 2, 330, C.line);
  text(s, "CAS OBJECT REUSE", 670, 178, 500, 26, { size: 16, bold: true, color: C.orange });
  text(s, "Duplicate immutable uploads can be skipped", 670, 222, 500, 74, { size: 28, bold: true, color: C.ink });
  text(s, "Value depends on same tenant repeats and avoided transfer exceeding hash and metadata work.", 670, 316, 500, 82, { size: 19, color: C.muted });
  rect(s, 64, 528, 1120, 2, C.line);
  text(s, "Commission 12 optional shared stores did not clear the durability gate.", 64, 568, 1120, 42, { size: 21, bold: true, color: C.ink });
  note(s, "Sources: Commission 7 Research Findings reports 50 writes coalesced to one on Workload I and a 15 to 30 virtual tick durability exposure. Commission 7 CAS results depend on payload size and cost profile. Commission 12 Durability and Concurrency Validation reports that BroccoliDB and CAS are not required for the minimum JoyRide plus single-flight candidate. Their current durability gate is false and incremental-value threshold is not cleared in the checked-in profile.");
}

// 16. Executive conclusion
{
  const s = newSlide(C.ink);
  heading(s, "GALX is best understood as duplicate work prevention", "EXECUTIVE CONCLUSION", true);
  text(s, "SUPPORTED IN THE SIMULATOR", 64, 180, 510, 28, { size: 16, bold: true, color: C.teal });
  text(s, "Reuse completed results when identity and freshness are safe. Join identical concurrent misses. Bypass requests where reuse is unlikely or unsafe.", 64, 230, 490, 174, { size: 24, bold: true, color: C.white });
  rect(s, 606, 182, 2, 336, "#46566B");
  text(s, "NOT ESTABLISHED IN PRODUCTION", 656, 180, 540, 28, { size: 16, bold: true, color: C.orange });
  text(s, "Real provider capacity, service level improvement, infrastructure reduction, durable shared state, and invoice savings.", 656, 230, 520, 142, { size: 23, color: C.white });
  text(s, "The notable model result is cross population: repeat reuse coincided with more cold requests served under a shared provider bottleneck.", 64, 562, 1112, 68, { size: 21, color: C.pale });
  note(s, "Summary sources: Commissions 7 to 14 reports and machine readable artifacts. Deterministic experiments support the mechanism and one modeled capacity transfer. They do not establish production throughput, real provider quotas, invoice reduction, or durability for optional shared stores. The original claim of less than 5 percent loss and 30 to 40 percent more jobs should not be used. Commission 13's 7 to 39 competing completion observation remains real within its simulation and deserves a clear, qualified presentation.");
}

// 17. Source and measurement notes
{
  const s = newSlide(C.ink2);
  heading(s, "Source notes and unresolved measurements", "APPENDIX", true);
  const values = [
    ["Item", "Evidence in the source package", "Treatment in this deck"],
    ["Commission 13 capacity ledger", "Prose: 80,251 released / 68,568 used. JSON: 80,595.4 / 68,666.4 slot-ms.", "Both pairs retained. Main figures follow saved JSON."],
    ["Unused headroom", "JSON records 10,263 slot-ms. Release minus reassignment equals 11,929 slot-ms.", "These are separate fields and are labeled separately."],
    ["Observation horizon", "Metadata says 60 seconds. Arrival span plus deadline gives 85 seconds.", "Use 85 seconds for the derived case horizon and disclose mismatch."],
    ["Full versus Direct", "Commission 7 high churn: 301,196 versus 302,512 synthetic units.", "Same seed, workload matrix, and cost profile. Full is worse by 1,316."],
    ["Production and economics", "All efficacy and capacity results are synthetic. Realized savings are $0.", "Do not translate model units into production outcomes."],
  ];
  table(s, values, 64, 154, 1152, 458, [{ mode: "fr", value: 0.85 }, { mode: "fr", value: 1.65 }, { mode: "fr", value: 1.25 }], { headerFill: "#263A52", bodyFill: C.ink2, altFill: "#22334A", bodyColor: C.white, border: "#506178", bodySize: 16, headerSize: 17, boldFirstColumn: true });
  text(s, "Sources: Commission 7–13 reports, JSON results, traces, ledgers and curves. The Commission 14 deck is the reviewed source presentation.", 64, 640, 1120, 36, { size: 15, color: C.pale });
  note(s, "The Commission 13 discrepancy note is docs/COMMISSION-14-LEDGER-DISCREPANCY.md. The high churn pair is from docs/COMMISSION-7-RESEARCH-FINDINGS.md, seed 42, 100 requests, Balanced synthetic profile. The window calculation follows src/core/simulation/capacity_study/executor.rs and runner.rs. Cost model outputs vary across commissions. The current source folder does not provide a run ID that resolves the two Commission 13 ledger pairs.");
}

if (presentation.slides.items.length !== 17) throw new Error(`Expected 17 slides, found ${presentation.slides.items.length}`);
await fs.mkdir(tempDir, { recursive: true });
await fs.mkdir(path.dirname(finalPath), { recursive: true });
await (await PresentationFile.exportPptx(presentation)).save(candidatePath);

const validationDir = path.join(tempDir, "validation");
await fs.mkdir(validationDir, { recursive: true });
const requiredNativeTableOwnerSlides = [5, 6, 17];
const requiredNativeChartOwnerSlides = [10, 11];
const finalResult = await finalizePresentation({
  workspaceDir,
  candidatePath,
  finalPath,
  pythonExecutable: runtimePython,
  integrityValidatorPath: path.join(skillDir, "container_tools/inspect_presentation_package_integrity.py"),
  layoutValidatorPath: path.join(skillDir, "container_tools/inspect_presentation_layout_geometry.py"),
  layoutArgs: [
    "--expected-slide-size-emu", "12192000,6858000",
    "--validate-bullet-geometry",
    "--validate-heading-fit",
    ...requiredNativeTableOwnerSlides.flatMap(n => ["--require-native-table-slide", String(n)]),
  ],
  requiredNativeTableOwnerSlides,
  requiredNativeChartOwnerSlides,
  materializeLiteralChartWorkbooks: true,
  fontPolicy: { basis: "reference", families: [FONT], referencePath: path.join(workspaceDir, "deliverables/THE-ZENITH-Commission-14.pptx"), referenceSha256: "57c6cb02378964a07af771b1e3a8b36a5b7f4ce83a0977c6dd295512a8405410" },
  verifyArtifactToolImport: true,
  receiptPath: path.join(validationDir, "THE-ZENITH-Selective-Capacity-Report.validation.json"),
});
console.log(JSON.stringify({ finalPath, font: FONT, slides: presentation.slides.items.length, finalResult }, null, 2));
