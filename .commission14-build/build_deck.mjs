// [LAYER: UI]
import fs from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { Presentation, PresentationFile } from "@oai/artifact-tool";

const workspaceDir = "/Users/bozoegg/Desktop/GALXAI";
const skillDir = "/Users/bozoegg/.codex/plugins/cache/openai-primary-runtime/presentations/26.909.11814/skills/presentations";
const tempDir = path.join(workspaceDir, ".commission14-build");
const candidatePath = path.join(tempDir, "commission14-candidate.pptx");
const finalPath = path.join(workspaceDir, "deliverables", "THE-ZENITH-Commission-14.pptx");
const { resolvePresentationFont, applyPresentationChartFont, finalizePresentation } = await import(pathToFileURL(path.join(skillDir, "container_tools/artifact_tool_utils.mjs")).href);

const FONT = resolvePresentationFont();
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

const results = JSON.parse(await fs.readFile(path.join(workspaceDir, "docs/COMMISSION-13-RESULTS.json"), "utf8"));
const saturation = JSON.parse(await fs.readFile(path.join(workspaceDir, "docs/COMMISSION-13-SATURATION-CURVES.json"), "utf8"));
const competition = results.constant_demand.find(x => x.name === "repetitive_vs_cold_unique" && x.capacity_profile === "provider_limited");
const direct = competition.runs.find(x => x.configuration === "A_direct_execution");
const pair = competition.runs.find(x => x.configuration === "D_joyride_plus_single_flight");
const directProvider = direct.provider_pools.find(x => x.provider_pool === "primary");
const pairProvider = pair.provider_pools.find(x => x.provider_pool === "primary");
const providerLedger = pair.resources.find(x => x.resource === "provider");
const capCurve = saturation.points.filter(x => x.capacity_profile === "provider_limited" && x.workload === "Workload B (Highly Repetitive)");
const directCurve = capCurve.filter(x => x.configuration === "A_direct_execution").sort((a, b) => a.offered_target_rps - b.offered_target_rps);
const pairCurve = capCurve.filter(x => x.configuration === "D_joyride_plus_single_flight").sort((a, b) => a.offered_target_rps - b.offered_target_rps);
const passCounts = Object.groupBy(saturation.points, x => x.configuration);
const passRows = Object.entries(passCounts).map(([name, rows]) => ({ name, pass: rows.filter(r => r.passes_predeclared_slo).length, total: rows.length }));
const allPointsPassed = saturation.points.filter(x => x.passes_predeclared_slo).length;
const released = providerLedger.capacity_released_vs_direct;
const reassigned = providerLedger.additional_useful_work_consumption;
const remaining = released - reassigned;
const providerRedundant = direct.resources.find(x => x.resource === "provider").redundant_work_consumption;
const pairRedundant = providerLedger.redundant_work_consumption;
const directEst = directCurve[0].estimated_max_sustainable_useful_rps;
const pairEst = Math.max(...pairCurve.map(x => x.estimated_max_sustainable_useful_rps));
const p95Series = [directCurve.map(x => x.request_latency_p95_ms), pairCurve.map(x => x.request_latency_p95_ms), pairCurve.map(() => results.predeclared_latency_slo_p95_ms)];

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

function newSlide(background = C.paper) {
  const slide = presentation.slides.add();
  slide.background.fill = background;
  return slide;
}

function heading(slide, title, eyebrow = "THE ZENITH / COMMISSION 14", dark = false) {
  text(slide, eyebrow, 64, 36, 600, 26, { size: 15, bold: true, color: dark ? C.teal : C.tealDark });
  text(slide, title, 64, 72, 1150, 62, { size: 40, bold: true, color: dark ? C.white : C.ink });
}

function note(slide, content) {
  slide.speakerNotes.textFrame.setText(content);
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

// 1. Cover
{
  const s = newSlide(C.ink);
  rect(s, 64, 82, 7, 194, C.teal);
  text(s, "THE ZENITH", 96, 78, 850, 56, { size: 22, bold: true, color: C.teal });
  text(s, "Making Existing Infrastructure\nDo More Useful Work", 96, 145, 1060, 170, { size: 54, bold: true, color: C.white });
  rect(s, 96, 360, 460, 2, C.orange);
  text(s, "Final research synthesis", 96, 384, 720, 42, { size: 24, color: C.pale });
  text(s, "GALXAI  /  Evidence from the available Commissions 3–13", 96, 602, 1060, 30, { size: 17, color: C.steel });
  note(s, "Scope: final synthesis of the Commission 3–13 reports and artifacts available in the workspace. No Commission 1 or 2 source artifact was present. All numerical capacity and efficacy results in this deck are deterministic synthetic studies, not production measurements.");
}

// 2. Verdict
{
  const s = newSlide(C.ink2);
  heading(s, "The evidence supports a narrow use case", "RESEARCH VERDICT", true);
  text(s, "NOT YET\nDEMONSTRATED", 64, 178, 480, 152, { size: 52, bold: true, color: C.orange });
  rect(s, 576, 184, 2, 370, "#46566B");
  text(s, "What the studies establish", 620, 186, 550, 34, { size: 22, bold: true, color: C.teal });
  text(s, "Repeated provider work can be prevented in matched synthetic comparisons.\n\nUnder a provider-bound profile, released capacity can serve more cold requests.\n\nThe effect depends on repetition, concurrency, freshness rules, and the active bottleneck.", 620, 234, 550, 250, { size: 22, color: C.white });
  text(s, "What remains unproven", 64, 440, 430, 34, { size: 22, bold: true, color: C.teal });
  text(s, "Production throughput, durable shared-state behavior, infrastructure cuts, and invoice savings. Realized production savings remain $0.", 64, 486, 476, 104, { size: 22, color: C.white });
  note(s, "Sources: Commission 12 production-readiness and controlled-deployment reports; Commission 13 results, capacity ledger, and production-readiness report. The verdict separates mechanism efficacy in synthetic experiments from maturity of deployment evidence.");
}

// 3. Mechanism diagram
{
  const s = newSlide(C.paper);
  heading(s, "GALX avoids repeat provider work when reuse is safe");
  const n1 = rect(s, 64, 236, 175, 86, C.ink2, C.ink2, 0, "roundRect");
  const n2 = rect(s, 300, 236, 215, 86, "#D8EEE9", "#D8EEE9", 0, "roundRect");
  const n3 = rect(s, 576, 236, 190, 86, "#D8EEE9", "#D8EEE9", 0, "roundRect");
  const n4 = rect(s, 827, 236, 190, 86, "#F8E6D2", "#F8E6D2", 0, "roundRect");
  const n5 = rect(s, 1070, 236, 150, 86, C.ink2, C.ink2, 0, "roundRect");
  text(s, "Logical\nrequest", 72, 247, 160, 64, { size: 22, bold: true, color: C.white, align: "center" });
  text(s, "Safety and\nfreshness gate", 308, 247, 198, 64, { size: 20, bold: true, color: C.ink, align: "center" });
  text(s, "JoyRide\nidentity lookup", 584, 247, 174, 64, { size: 20, bold: true, color: C.ink, align: "center" });
  text(s, "Single-flight\njoin or lead", 835, 247, 174, 64, { size: 20, bold: true, color: C.ink, align: "center" });
  text(s, "Provider\nexecution", 1078, 247, 134, 64, { size: 20, bold: true, color: C.white, align: "center" });
  connector(s, n1, n2);
  connector(s, n2, n3);
  connector(s, n3, n4);
  connector(s, n4, n5, C.orange);
  text(s, "Eligible repeat", 594, 342, 164, 24, { size: 15, bold: true, color: C.tealDark, align: "center" });
  text(s, "Cache hit returns prior result", 541, 386, 332, 30, { size: 18, color: C.tealDark, align: "center" });
  rect(s, 577, 375, 190, 3, C.tealDark);
  text(s, "Unsafe, stale, side-effecting, or low-reuse requests bypass to direct execution.", 64, 486, 1015, 52, { size: 21, bold: true, color: C.ink });
  text(s, "BroccoliDB and CAS address separate persistence and object-duplication costs.", 64, 552, 1090, 34, { size: 18, color: C.muted });
  note(s, "Mechanism model: direct bypass protects unsuitable work. JoyRide reuses a valid, identity-bound result. Single-flight consolidates concurrent identical misses. BroccoliDB/buffering and CAS are separate optional mechanisms, not required in the minimum provider-reuse candidate. Sources: Commissions 3–6 architecture and hardening; Commission 12 cache correctness; Commission 13 architecture report.");
}

// 4. Mechanism evidence
{
  const s = newSlide(C.white);
  heading(s, "Each mechanism addresses a different source of waste");
  const values = [
    ["Mechanism", "Strongest evidence", "Use boundary"],
    ["JoyRide", "Completed repeats avoid provider execution", "Read-only, stable identity, bounded freshness"],
    ["Single-flight", "Concurrent identical misses share one leader", "Adds little for serial requests"],
    ["JoyRide + single-flight", "Covers completed repeats and overlapping misses", "Minimum candidate when both patterns exist"],
    ["BroccoliDB / buffering", "Coalesces writes in synthetic tests", "DB bill and durable shared state remain unproven"],
    ["CAS", "Deduplicates immutable object payloads", "Hashing and storage overhead can offset value"],
    ["Full GALX", "Can lead in selected cost profiles", "No universal win; more overhead and failure modes"],
    ["Selective GALX", "Keeps direct bypass for low-reuse work", "Best general policy hypothesis, not proven optimum"],
    ["Direct", "Avoids optimization overhead", "Preferred for cold, unsafe, or side-effecting work"],
  ];
  table(s, values, 64, 157, 1152, 500, [{ mode: "fr", value: 1.15 }, { mode: "fr", value: 1.6 }, { mode: "fr", value: 1.75 }], { bodySize: 17, headerSize: 18, boldFirstColumn: true });
  note(s, "Sources: Commission 7 research findings; Commission 8 strategy comparison; Commission 9 and 10 workload studies; Commission 11 economic attribution; Commission 12 minimum candidate and durability validation; Commission 13 competition, capacity, and production-readiness reports.");
}

// 5. Best overall strategy
{
  const s = newSlide(C.ink);
  heading(s, "Selective composition is the strongest general strategy", "POLICY CHOICE", true);
  text(s, "A static pair can lead in a narrow workload. A selective policy keeps the pair where reuse is safe and useful, then bypasses directly elsewhere.", 64, 164, 1030, 88, { size: 28, bold: true, color: C.white });
  rect(s, 64, 300, 336, 3, C.teal);
  rect(s, 470, 300, 336, 3, C.orange);
  rect(s, 876, 300, 336, 3, C.coral);
  text(s, "STATIC CONFIGURATION", 64, 326, 336, 26, { size: 16, bold: true, color: C.teal });
  text(s, "Strongest local result\nHigh reuse can justify JoyRide.\nConcurrent duplicates can justify single-flight.", 64, 369, 336, 124, { size: 21, color: C.white });
  text(s, "ADAPTIVE SELECTION", 470, 326, 336, 26, { size: 16, bold: true, color: C.orange });
  text(s, "Useful safety policy\nSelects direct for cold and churn.\nDecision overhead can erase small gains.", 470, 369, 336, 124, { size: 21, color: C.white });
  text(s, "ORACLE UPPER BOUND", 876, 326, 336, 26, { size: 16, bold: true, color: C.coral });
  text(s, "Not deployable evidence\nCommission 8 uses future information.\nTreat it as a ceiling only.", 876, 369, 336, 124, { size: 21, color: C.white });
  text(s, "Commission 10 adaptive composition trailed its static map on nine of ten workloads in the tested balanced profile.", 64, 552, 1120, 52, { size: 19, color: C.pale });
  note(s, "Sources: Commission 8 research findings (predictive methods often lost to existing adaptive/static methods; oracle is a future-informed upper bound); Commission 10 research findings and results (adaptive composition beat static mapping only on uniform random and remained more expensive than Direct there; static beat adaptive on the other nine). Commission 13 workload comparison shows selective bypass keeps direct behavior for cold/high-churn cases.");
}

// 6. Minimum effective composition
{
  const s = newSlide(C.paper);
  heading(s, "The minimum mechanism depends on arrival pattern");
  text(s, "SERIAL REPEATS", 64, 176, 350, 26, { size: 16, bold: true, color: C.tealDark });
  text(s, "JoyRide", 64, 218, 360, 56, { size: 42, bold: true, color: C.ink });
  text(s, "A valid prior result prevents another provider call.", 64, 288, 360, 80, { size: 21, color: C.muted });
  rect(s, 453, 176, 2, 290, C.line);
  text(s, "SIMULTANEOUS IDENTICAL MISSES", 512, 176, 600, 26, { size: 16, bold: true, color: C.tealDark });
  text(s, "Single-flight", 512, 218, 590, 56, { size: 42, bold: true, color: C.ink });
  text(s, "One leader executes while matching requests wait for its result.", 512, 288, 610, 80, { size: 21, color: C.muted });
  rect(s, 64, 422, 1112, 2, C.line);
  text(s, "WHEN BOTH OCCUR", 64, 454, 250, 25, { size: 16, bold: true, color: C.orange });
  text(s, "Use the pair. Do not add database and object-store mechanisms without a separate measured need.", 64, 494, 1112, 62, { size: 24, bold: true, color: C.ink });
  text(s, "Commission 13 sequential repetition: JoyRide and the pair have identical provider results. Commission 11–12 concurrent workloads: the pair prevents calls that cache reuse alone cannot prevent.", 64, 587, 1112, 48, { size: 17, color: C.muted });
  note(s, "Sources: Commission 11 interaction and static/adaptive findings; Commission 12 minimum candidate and concurrent duplicate replay; Commission 13 provider-limited repetitive-versus-cold comparison. The Commission 13 repetitive target is sequentially repeated rather than a concurrent duplicate population, so Single-flight adds no measured provider benefit there.");
}

// 7. Matched comparison
{
  const s = newSlide(C.ink2);
  heading(s, "The matched provider-bound case changes completions", "COMMISSION 13 / SEED 42", true);
  const values = [
    ["Measure", "Direct", "JoyRide or pair"],
    ["Requests received", "80", "80"],
    ["Initial provider requests", "80", "63"],
    ["Provider attempts started (net)", "71", "68"],
    ["Provider slot-time consumed", "169,372 ms", "159,737 ms"],
    ["Target completions", "8 / 40", "40 / 40"],
    ["Cold competitor completions", "7 / 40", "39 / 40"],
    ["Redundant provider slot-time", "134,269 ms", "17,271 ms"],
    ["Request p95", "6,000 ms", "5,111 ms"],
  ];
  table(s, values, 64, 157, 920, 440, [{ mode: "fr", value: 1.45 }, { mode: "fr", value: 0.85 }, { mode: "fr", value: 1.15 }], { headerFill: "#263A52", bodyFill: C.ink2, altFill: "#22334A", bodyColor: C.white, border: "#506178", bodySize: 18, headerSize: 18, boldFirstColumn: true });
  text(s, "+32", 1030, 218, 200, 72, { size: 56, bold: true, color: C.teal, align: "center" });
  text(s, "additional cold-unique\ncompeting completions", 1000, 298, 250, 70, { size: 19, color: C.white, align: "center" });
  text(s, "One of 80 requests fails under the optimized model. The remaining latency still misses the 3-second gate.", 1000, 413, 230, 120, { size: 18, color: C.pale, align: "center" });
  note(s, "Source: docs/COMMISSION-13-RESULTS.json constant_demand row repetitive_vs_cold_unique, provider_limited profile. Both target and cold-unique competing populations contain 40 requests. The table compares the direct baseline with JoyRide and D_joyride_plus_single_flight, which have the same provider attempt/completion values for this sequential target case. Provider slot-time consumed is 169,372 ms direct and 159,737 ms for JoyRide/pair. Initial provider requests fall 80 to 63, while attempts started fall 71 to 68 net of retries, so do not call all 17 prevented dispatches matched attempts avoided. The 32 additional competitor completions are cold-unique logical requests, not provider attempts. The saved ledger has 65 direct failures/deadlines and 1 optimized failure/deadline. p95 remains above the 3,000ms gate.");
}

// 8. Capacity flow
{
  const s = newSlide(C.paper);
  heading(s, "Released provider time was partly reassigned to useful work");
  text(s, "REDUNDANT SLOT-TIME", 64, 163, 400, 26, { size: 16, bold: true, color: C.muted });
  text(s, `${providerRedundant.toLocaleString()} ms`, 64, 197, 380, 52, { size: 38, bold: true, color: C.ink });
  text(s, "Direct execution", 64, 249, 380, 24, { size: 17, color: C.muted });
  text(s, `${pairRedundant.toLocaleString()} ms`, 448, 197, 380, 52, { size: 38, bold: true, color: C.tealDark });
  text(s, "JoyRide and pair", 448, 249, 380, 24, { size: 17, color: C.muted });
  text(s, "116,998 ms less redundant provider slot-time", 850, 207, 342, 42, { size: 21, bold: true, color: C.ink });
  text(s, "Capacity ledger", 64, 335, 260, 26, { size: 16, bold: true, color: C.muted });
  const barX = 64, barY = 382, barW = 1120, barH = 62;
  const useW = barW * reassigned / released;
  rect(s, barX, barY, useW, barH, C.tealDark);
  rect(s, barX + useW, barY, barW - useW, barH, C.orange);
  text(s, `${reassigned.toLocaleString()} slot-ms reassigned`, barX + 18, barY + 13, useW - 35, 34, { size: 21, bold: true, color: C.white });
  text(s, `${remaining.toLocaleString()} ms`, barX + useW + 5, barY + 12, barW - useW - 10, 36, { size: 17, bold: true, color: C.ink, align: "center" });
  text(s, `${released.toLocaleString()} slot-ms released in the saved machine ledger`, 64, 460, 1120, 36, { size: 21, bold: true, color: C.ink });
  const classifications = [
    ["ELIMINATED", "17 fewer initial provider dispatches"],
    ["CONSOLIDATED", "Single-flight joins overlapping misses"],
    ["DEFERRED", "Retries run later; they still consume time"],
    ["REASSIGNED", "68,666 slot-ms to 32 cold completions"],
    ["DUPLICATED ATTEMPTS", "5 retries above 63 initial calls"],
    ["OVERHEAD", "14.4 CPU-ms; 29.49B byte-ms retained"],
  ];
  const positions = [[64, 510], [448, 510], [832, 510], [64, 588], [448, 588], [832, 588]];
  classifications.forEach(([label, detail], i) => {
    const [x, y] = positions[i];
    text(s, label, x, y, 348, 22, { size: 15, bold: true, color: i === 3 ? C.tealDark : (i === 5 ? C.orange : C.muted) });
    text(s, detail, x, y + 24, 348, 40, { size: 17, color: C.ink });
  });
  note(s, `Source: docs/COMMISSION-13-RESULTS.json, provider_limited repetitive_vs_cold_unique row, D_joyride_plus_single_flight. The saved machine ledger reports ${released} slot-ms capacity_released_vs_direct and ${reassigned} slot-ms additional_useful_work_consumption. Their arithmetic difference is ${remaining.toFixed(1)} slot-ms. Redundant slot-time falls from ${providerRedundant} to ${pairRedundant}. The capacity-flow bar and remaining amount are synthetic ledger attributions, not measured vendor reservation time. The initial request count drops by 17; attempts started fall by only 3 net because retry behavior differs. The optimized row has 63 initial requests and 68 attempts started, including five retry attempts. Single-flight consolidation is not incremental in this sequential target case. Modeled cache overhead includes 14.4 CPU-ms and 29,491,200,000 byte-ms. The prose summary docs/COMMISSION-13-RESEARCH-FINDINGS.md and the Commission 14 brief instead state 80,251 and 68,568; see appendix for the conflict.`);
}

// 9. Saturation curve
{
  const s = newSlide(C.white);
  heading(s, "The optimized curve still misses most offered-load gates");
  text(s, "Provider-limited repetitive profile, p95 latency by offered target load", 64, 142, 940, 28, { size: 18, color: C.muted });
  const chart = s.charts.add("line", {
    position: { left: 52, top: 176, width: 900, height: 420 },
    categories: directCurve.map(x => String(x.offered_target_rps)),
    series: [
      { name: "Direct", values: p95Series[0], line: { style: "solid", fill: C.coral, width: 3 }, marker: { symbol: "circle", size: 7 } },
      { name: "JoyRide + Single-flight", values: p95Series[1], line: { style: "solid", fill: C.tealDark, width: 3 }, marker: { symbol: "circle", size: 7 } },
      { name: "3,000 ms gate", values: p95Series[2], line: { style: "dashed", fill: C.orange, width: 2 } },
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
  text(s, "0 / 5", 1000, 228, 210, 56, { size: 42, bold: true, color: C.coral, align: "center" });
  text(s, "direct load points pass", 976, 286, 260, 28, { size: 18, color: C.muted, align: "center" });
  text(s, "1 / 5", 1000, 368, 210, 56, { size: 42, bold: true, color: C.tealDark, align: "center" });
  text(s, "pair load points pass", 976, 426, 260, 28, { size: 18, color: C.muted, align: "center" });
  text(s, `Rate estimates: ${directEst.toFixed(2)} direct, up to ${pairEst.toFixed(2)} pair RPS`, 976, 496, 260, 86, { size: 19, bold: true, color: C.ink, align: "center" });
  note(s, "Source: docs/COMMISSION-13-SATURATION-CURVES.json, Workload B (Highly Repetitive), provider_limited. Lines show the saved p95 at offered rates 1, 2, 4, 8, and 12 RPS. Acceptance gates are p95 ≤ 3,000 ms, error ≤ 1%, utilization ≤ 85%. The pair passes only the 2 RPS point. Rate estimates (direct 2.3529; pair maximum 7.4419) come from profile capacity calculations, not observed sustainable throughput. This slide shows one synthetic curve, not a production performance promise.");
}

// 10. Aggregate saturation
{
  const s = newSlide(C.ink);
  heading(s, "Across the full sweep, selective policy leads but direct remains competitive", "1,050 SYNTHETIC POINTS", true);
  const labels = ["Direct", "JoyRide", "Single-flight", "Pair", "Full GALX", "Selective"];
  const configs = ["A_direct_execution", "B_joyride_only", "C_single_flight_only", "D_joyride_plus_single_flight", "E_full_galx_reference", "F_selective_galx_with_bypass"];
  const values = configs.map(c => passRows.find(r => r.name === c).pass);
  const chart = s.charts.add("bar", {
    position: { left: 50, top: 170, width: 820, height: 430 },
    categories: labels,
    series: [{ name: "Points passing all gates", values, fill: C.teal, points: values.map((_, idx) => ({ idx, fill: idx === 5 ? C.orange : (idx === 4 ? C.coral : C.teal) })) }],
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
  text(s, `${allPointsPassed} / 1,050`, 930, 228, 270, 66, { size: 43, bold: true, color: C.orange, align: "center" });
  text(s, "points pass all three gates", 930, 296, 270, 34, { size: 19, color: C.white, align: "center" });
  text(s, "32.5% of the sweep", 930, 366, 270, 34, { size: 21, bold: true, color: C.teal, align: "center" });
  text(s, "Each configuration contributes 175 points. The combined pair passes 57. Direct passes 69 across the broad workload and resource mix.", 930, 432, 270, 132, { size: 18, color: C.pale, align: "center" });
  note(s, "Source: docs/COMMISSION-13-SATURATION-CURVES.json. Counts are calculated from all 1,050 points, with 175 for each configuration. Passing requires all predeclared latency, error-rate, and utilization gates. Counts: direct 69, JoyRide 54, single-flight 56, pair 57, full GALX 44, selective 61. The higher direct pass count than pair is evidence against a universal optimization claim.");
}

// 11. Bottleneck boundary
{
  const s = newSlide(C.paper);
  heading(s, "Capacity relief depends on which resource is binding");
  text(s, "Reduced provider work", 64, 206, 290, 84, { size: 30, bold: true, color: C.ink, align: "center" });
  rect(s, 64, 300, 290, 4, C.tealDark);
  text(s, "Creates provider headroom", 64, 326, 290, 62, { size: 22, color: C.tealDark, align: "center" });
  rect(s, 424, 176, 2, 364, C.line);
  const resources = ["Provider", "CPU", "Database", "Network", "Memory", "Storage"];
  const outcomes = ["May serve more work", "Can bind after provider relief", "Can bind after provider relief", "Can bind after provider relief", "Cache time can add pressure", "CAS or buffering can add pressure"];
  resources.forEach((name, i) => {
    const yy = 174 + i * 62;
    text(s, name, 480, yy, 190, 34, { size: 21, bold: true, color: i === 0 ? C.tealDark : C.ink });
    rect(s, 680, yy + 16, 32, 2, i === 0 ? C.tealDark : C.orange);
    text(s, outcomes[i], 738, yy, 460, 38, { size: 18, color: C.muted });
  });
  text(s, "Provider slot-time is only one dimension of application capacity.", 64, 548, 1110, 44, { size: 22, bold: true, color: C.ink });
  text(s, "Commission 13 assigns CPU, DB, network, memory, and storage as the limit in separate synthetic profiles.", 64, 600, 1110, 30, { size: 17, color: C.muted });
  note(s, "Sources: Commission 13 capacity study, profile JSON, saturation curves, and capacity liberation model. Provider limitation in the central demonstration permits reassignment. CPU, database, network, memory, and storage profiles show resource-specific limits. The post-optimization bottleneck may move. No equivalent application RPS increase is implied by fewer provider calls.");
}

// 12. Suitability matrix
{
  const s = newSlide(C.white);
  heading(s, "Workload suitability matrix");
  const values = [
    ["Workload", "Recommended behavior", "Guardrail"],
    ["Stable repeat, read-only", "JoyRide; pair for overlapping misses", "Explicit identity and bounded freshness"],
    ["Concurrent identical requests", "Single-flight or pair", "Timeout, leader-failure, and waiter tests"],
    ["Zipfian or high reuse", "Selective optimization", "Measure realized hit share first"],
    ["Cold unique or high churn", "Direct", "Avoid lookup and retention overhead"],
    ["Large payload", "Direct until separately validated", "Payload movement can dominate"],
    ["Adversarial or side effects", "Direct bypass", "Fail closed on reuse eligibility"],
    ["Database-heavy", "Evaluate buffering independently", "Prove durability and bill impact"],
    ["CPU, network, memory, storage bound", "Optimize the active resource", "Provider savings may not raise throughput"],
  ];
  table(s, values, 64, 157, 1152, 500, [{ mode: "fr", value: 1.0 }, { mode: "fr", value: 1.2 }, { mode: "fr", value: 1.4 }], { bodySize: 17, headerSize: 18, boldFirstColumn: true });
  text(s, "Research recommendation only. It does not authorize production rollout.", 64, 674, 1100, 24, { size: 16, bold: true, color: C.tealDark });
  note(s, "Sources: Commission 7–10 workload matrices; Commission 12 controlled-deployment and minimum-candidate reports; Commission 13 representative workload validation and results. Side-effecting calls are excluded from reuse unless separately proven safe. Large-payload conclusions vary by scenario and require local validation.");
}

// 13. Economics
{
  const s = newSlide(C.ink2);
  heading(s, "Operation reductions do not equal invoice reductions", "ECONOMIC BOUNDARY", true);
  text(s, "$100,000", 64, 166, 400, 72, { size: 55, bold: true, color: C.white });
  text(s, "hypothetical infrastructure envelope", 64, 242, 440, 30, { size: 18, color: C.pale });
  rect(s, 64, 307, 520, 54, C.tealDark);
  rect(s, 584, 307, 520, 54, C.ink);
  text(s, "$50,000 database", 80, 317, 488, 32, { size: 20, bold: true, color: C.white });
  text(s, "$50,000 other infrastructure", 600, 317, 488, 32, { size: 20, bold: true, color: C.white });
  text(s, "$22,500", 64, 404, 300, 48, { size: 34, bold: true, color: C.teal });
  text(s, "hypothesized DB coverage ceiling", 64, 451, 470, 28, { size: 17, color: C.pale });
  text(s, "$4,000–$7,500", 64, 512, 360, 48, { size: 32, bold: true, color: C.orange });
  text(s, "separate unresolved DB waste hypothesis", 64, 562, 470, 48, { size: 17, color: C.pale });
  rect(s, 623, 402, 2, 183, "#53657A");
  text(s, "$0", 687, 411, 240, 64, { size: 52, bold: true, color: C.coral });
  text(s, "realized production savings", 687, 482, 446, 34, { size: 21, bold: true, color: C.white });
  text(s, "C11's ~$37k modeled net and C12's ~$81–$2,580 selected scenarios use different cost profiles. Neither is an invoice result.", 687, 529, 500, 60, { size: 16, color: C.pale });
  note(s, "Sources: Commission 11–13 economic reports and JSON artifacts. The user-specified envelope has $50k DB spend and $50k other infrastructure. The maximum addressed DB share is 45% or $22,500. The separate 8–15% unresolved-waste range equals $4,000–$7,500. Commission 11's synthetic hybrid projection and Commission 12's published-price scenario have different assumptions and are intentionally not blended. Commission 13 reports $0 realized portfolio savings. Fixed provisioned costs, minimum charges, thresholds, and GALX overhead matter.");
}

// 14. Scorecard
{
  const s = newSlide(C.paper);
  heading(s, "Evidence scorecard");
  const values = [
    ["Claim", "Classification", "Boundary"],
    ["Redundant execution elimination", "Matched synthetic comparison", "Workload and identity dependent"],
    ["Provider capacity liberation", "Causal ledger attribution", "Synthetic provider model"],
    ["Useful competing work", "Deterministic simulation", "32 more completions in one case"],
    ["Throughput improvement", "Workload-dependent", "No universal multiplier"],
    ["Workload-aware selection", "Matched synthetic comparison", "Selection cost and stability remain"],
    ["Database operation reduction", "Demonstrated in simulation", "Invoice and durability unresolved"],
    ["Correctness and durability", "Bounded correctness demonstrated", "Optional shared-store durability incomplete"],
    ["Production scalability", "Not demonstrated", "No staging or production run"],
    ["Expansion avoidance", "Modeled, not calibrated", "No real instances or reservations"],
    ["Invoice reduction", "Not demonstrated", "$0 realized"],
  ];
  table(s, values, 64, 148, 1152, 520, [{ mode: "fr", value: 1.0 }, { mode: "fr", value: 1.25 }, { mode: "fr", value: 1.35 }], { bodySize: 16, headerSize: 18, boldFirstColumn: true });
  note(s, "Sources: Commission 3–6 correctness reports, repository acceptance tests; Commission 7–13 synthetic efficacy, economic, correctness, capacity, and production-readiness artifacts. Labels describe the strongest evidence available for each distinct claim. One synthetic result does not establish another.");
}

// 15. Conclusion
{
  const s = newSlide(C.ink);
  heading(s, "A research candidate, not a production conclusion", "FINAL VERDICT / NOT YET DEMONSTRATED", true);
  text(s, "The supported claim", 64, 180, 430, 32, { size: 20, bold: true, color: C.teal });
  text(s, "On stable, reusable work, GALX can stop repeated provider execution. Under a modeled provider bottleneck, some released capacity can complete additional useful requests.", 64, 224, 490, 188, { size: 25, bold: true, color: C.white });
  rect(s, 606, 184, 2, 356, "#46566B");
  text(s, "The next evidence", 656, 180, 430, 32, { size: 20, bold: true, color: C.orange });
  text(s, "A representative consented replay with real limits and per-resource telemetry.\n\nDurability and isolation checks under restart and concurrent failure.\n\nCapacity and invoice reconciliation before any savings claim.", 656, 224, 528, 256, { size: 22, color: C.white });
  text(s, "The evidence supports stopping work that truly repeats, then measuring whether the released resource serves useful demand.", 64, 576, 1115, 56, { size: 21, color: C.pale });
  note(s, "Final conclusion: Not Yet Demonstrated. This is not evidence that GALX has no value. It is a boundary on what current simulations establish. Future work should use the acceptance requirements in Commission 12/13 production-readiness reports and reconcile operations to real resource and invoice lines. No further commission is needed to state these validation requirements.");
}

// 16. Appendix: program map
{
  const s = newSlide(C.white);
  heading(s, "Appendix: how the research program accumulated evidence");
  const values = [
    ["Commissions", "Contribution", "Representative source"],
    ["3–6", "Architecture, identity, fault handling, isolation, CAS integrity, correctness", "Commission 4/5/6 Zenith reports; acceptance tests"],
    ["7–8", "Workload efficacy, negative reuse cases, adaptive/predictive limits", "Commission 7/8 research findings"],
    ["9–10", "Mechanism composition, interaction, transitions, tenant and decision costs", "Commission 9/10 results JSON"],
    ["11", "Synthetic resource costs and economic attribution", "Commission 11 results and attribution"],
    ["12", "Provider execution replay, prices, minimum candidate, correctness gates", "Commission 12 results and durability validation"],
    ["13", "Provider scheduling, saturation, resource ledgers, capacity reassignment", "Commission 13 results, trace, saturation curves"],
    ["1–2", "No source artifact available in this workspace", "Not inferred in this synthesis"],
  ];
  table(s, values, 64, 157, 1152, 470, [{ mode: "fr", value: 0.55 }, { mode: "fr", value: 1.6 }, { mode: "fr", value: 1.2 }], { bodySize: 17, headerSize: 18, boldFirstColumn: true });
  text(s, "Every quantitative conclusion in the main deck points to a named source report or machine-readable artifact.", 64, 646, 1130, 34, { size: 18, color: C.tealDark });
  note(s, "All commission source filenames are under docs/. Commissions 1 and 2 were not found in the repository file inventory; this absence is a source limitation, not an inference about what they found.");
}

// 17. Appendix: discrepancy audit
{
  const s = newSlide(C.ink2);
  heading(s, "Appendix: Commission 13 text and machine ledger disagree", "SOURCE RECONCILIATION", true);
  const values = [
    ["Measure", "Commission 13 prose / brief", "Saved results ledger"],
    ["Initial provider requests", "80 → 63", "80 → 63"],
    ["Redundant slot-time", "134,269 → 17,271 ms", "134,269 → 17,271 ms"],
    ["Capacity released", "80,251 slot-ms", "80,595.4 slot-ms"],
    ["Additional useful consumption", "68,568 slot-ms", "68,666.4 slot-ms"],
    ["Additional competing completions", "32", "32"],
  ];
  table(s, values, 64, 178, 1120, 354, [{ mode: "fr", value: 1.0 }, { mode: "fr", value: 1.15 }, { mode: "fr", value: 1.15 }], { headerFill: "#263A52", bodyFill: C.ink2, altFill: "#22334A", bodyColor: C.white, border: "#506178", bodySize: 18, headerSize: 18, boldFirstColumn: true });
  text(s, "This deck uses the exact row in COMMISSION-13-RESULTS.json for its primary figures. The prose pair is retained here as an unresolved earlier or alternate summary; the artifact set lacks a run ID to identify its source.", 64, 566, 1112, 74, { size: 20, color: C.pale });
  note(s, "Source comparison: docs/COMMISSION-13-RESEARCH-FINDINGS.md contains 80,251 and 68,568. The Commission 14 brief repeats these. docs/COMMISSION-13-RESULTS.json constant_demand[repetitive_vs_cold_unique, provider_limited] reports 80,595.4 and 68,666.4. Initial provider requests, redundant provider slot-time, and additional competing completions match. No distinct run identifier or alternate JSON ledger was found, so the two pairs are presented separately and not merged. The primary comparison in this deck follows the machine-readable results ledger.");
}

await fs.mkdir(tempDir, { recursive: true });
await fs.mkdir(path.dirname(finalPath), { recursive: true });
const candidate = await PresentationFile.exportPptx(presentation);
await candidate.save(candidatePath);

const validationDir = path.join(tempDir, "validation");
await fs.mkdir(validationDir, { recursive: true });
const tableSlides = [4, 7, 12, 14, 16, 17];
const chartSlides = [9, 10];
const finalResult = await finalizePresentation({
  workspaceDir,
  candidatePath,
  finalPath,
  pythonExecutable: "/Users/bozoegg/.cache/codex-runtimes/codex-primary-runtime/dependencies/python/bin/python3.12",
  integrityValidatorPath: path.join(skillDir, "container_tools/inspect_presentation_package_integrity.py"),
  layoutValidatorPath: path.join(skillDir, "container_tools/inspect_presentation_layout_geometry.py"),
  layoutArgs: ["--expected-slide-size-emu", "12192000,6858000", "--validate-bullet-geometry", "--validate-heading-fit", ...tableSlides.flatMap(n => ["--require-native-table-slide", String(n)])],
  requiredNativeTableOwnerSlides: tableSlides,
  requiredNativeChartOwnerSlides: chartSlides,
  materializeLiteralChartWorkbooks: true,
  fontPolicy: { basis: "design", families: [FONT] },
  verifyArtifactToolImport: true,
  receiptPath: path.join(validationDir, "THE-ZENITH-Commission-14-final2.validation.json"),
});
console.log(JSON.stringify({ finalPath, font: FONT, slides: presentation.slides.items.length, finalResult }, null, 2));
