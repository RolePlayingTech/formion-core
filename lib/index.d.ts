export type WasmSource =
  | WebAssembly.Module
  | WebAssembly.Instance
  | FormionEngine
  | ArrayBuffer
  | ArrayBufferView
  | Response
  | URL
  | string
  | Promise<
      | WebAssembly.Module
      | WebAssembly.Instance
      | FormionEngine
      | ArrayBuffer
      | ArrayBufferView
      | Response
      | URL
      | string
    >;

export type FormionDialect = "pipe" | "formion-pipe" | "a" | "default" | "compact" | "dsl" | "formion-dsl" | "b";
export type FormionUnit = "m" | "cm" | "mm" | "um" | "in" | "ft";
export type FormionExportFormat = "glb" | "step" | "stp" | "3mf" | "stl" | "obj" | "svg" | "png";
export type FormionView =
  | "quad"
  | "front"
  | "back"
  | "right"
  | "left"
  | "top"
  | "iso"
  | "wire"
  | "wireframe"
  | "section"
  | "section:x"
  | "section:y"
  | "section:z"
  | "cutaway"
  | "scale"
  | "ruler"
  | "anim";
export type FormionRenderView = FormionView;

export interface FormionSyncStatus {
  rev: number;
  stale_render: boolean;
  stale_export: boolean;
  parts: number;
  last_part: string | null;
  text: string;
  consumed_helpers?: string[];
}

export interface FormionLintFinding {
  severity: "warn" | "info";
  code: string;
  part: string;
  message: string;
}

export interface FormionPartContact {
  a: string;
  b: string;
  kind: "Intersecting" | "FlushContact" | "NearGap" | "Disjoint";
  min_distance: number;
}

export interface FormionLintReport {
  clean: boolean;
  findings: FormionLintFinding[];
  contacts: FormionPartContact[];
  text: string;
  critique: string | null;
}

export interface FormionInvariants {
  verts: number;
  edges: number;
  faces: number;
  tris: number;
  watertight: boolean;
  non_manifold_edges: number;
  non_manifold_verts: number;
  boundary_edges: number;
  euler: number;
  genus: number;
  consistent_winding: boolean;
  degenerate_faces: number;
  nan_verts: number;
  components: number;
  signed_volume: number;
  volume: number;
  surface_area: number;
  bbox_min: [number, number, number];
  bbox_max: [number, number, number];
  size: [number, number, number];
  tags: Record<string, number>;
}

export interface FormionPlanarRegion {
  orientation: string;
  normal: [number, number, number];
  offset: number;
  area: number;
  centroid: [number, number, number];
  bbox_min: [number, number, number];
  bbox_max: [number, number, number];
  span: [number, number, number];
  face_count: number;
}

export interface FormionCylindricalFeature {
  kind: "bore" | "boss" | string;
  axis_label: string;
  axis: [number, number, number];
  center: [number, number, number];
  radius: number;
  diameter: number;
  height: number;
  arc_deg: number;
  face_count: number;
}

export interface FormionWallThickness {
  min: number;
  p01: number;
  median: number;
  samples: number;
}

export interface FormionMeshFeatures {
  bbox_min: [number, number, number];
  bbox_max: [number, number, number];
  size: [number, number, number];
  center: [number, number, number];
  surface_area: number;
  symmetry: [boolean, boolean, boolean];
  wall_thickness: FormionWallThickness | null;
  planes: FormionPlanarRegion[];
  cylinders: FormionCylindricalFeature[];
}

export interface FormionFeaturesResult {
  part: string;
  unit: FormionUnit | string;
  text: string;
  features: FormionMeshFeatures;
}

export interface FormionObservation {
  ok: boolean;
  elapsed_ms: number;
  parts: Record<string, FormionInvariants>;
  diff: string;
  warnings: string[];
  text: string;
}

export interface LoadFormionOptions {
  /** Create a fresh WebAssembly.Instance instead of reusing the cached engine. */
  fresh?: boolean;
}

export interface SessionEvalOptions {
  /** Modeling notation: `"pipe"` (default) or `"compact"`. */
  dialect?: FormionDialect;
  /** Roll back automatically if strict manifold/invariant checks fail (default `true`). */
  strict?: boolean;
  /** Model unit (`m|cm|mm|um|in|ft`; defaults to current scene unit / `"m"`). */
  unit?: FormionUnit | string;
}

export interface EvalOptions extends SessionEvalOptions {
  /** Optional WASM module/bytes/Response/URL for edge & browser runtimes. */
  wasm?: WasmSource;
}

export interface ExportOptions extends EvalOptions {
  /** Named part to export (defaults to the last assigned part). */
  part?: string;
  /** Combine/export all named scene parts instead of only the last part (`.glb`, `.png`, `.svg`). */
  scene?: boolean;
  /** Render resolution in pixels for PNG exports (default `512`). */
  size?: number;
  /** Camera, diagnostic, or storyboard view for PNG renders (`quad|front|back|right|left|top|iso|wire|section[:x|y|z]|scale|anim[:clip[:cam]]|anim@<t>`, default `"quad"`). */
  view?: FormionRenderView | string;
  /** Optional animation timestamp in seconds to freeze a static posed frame before export/render. */
  time?: number;
  /** Optional animation clip name used with `time` or `view: "anim"`. */
  clip?: string;
}

export interface EngineSpecOptions {
  dialect?: FormionDialect;
  gbnf?: boolean;
}

export interface SpecOptions extends EngineSpecOptions {
  /** Optional WASM module/bytes/Response/URL for edge & browser runtimes. */
  wasm?: WasmSource;
}

export interface TopicOptions {
  /** Optional WASM module/bytes/Response/URL for edge & browser runtimes. */
  wasm?: WasmSource;
}

/** Stateful transactional modeling session backed by the WASM engine. */
export class FormionSession {
  /** Set the session model unit (`m`, `cm`, `mm`, `um`, `in`, `ft`). */
  setUnit(unit: FormionUnit | string): string;
  /** Attach an in-memory binary asset (`.glb`, `.obj`, `.stl`) for `load("name")` calls in WASM. */
  insertAsset(name: string, bytes: Uint8Array | ArrayBuffer | ArrayLike<number>): string;
  /** Evaluate a modeling script transactionally and return invariants + diff. */
  eval(code: string, opts?: SessionEvalOptions): FormionObservation;
  /** Inspect current scene invariants without mutating state. */
  inspect(): FormionObservation;
  /** Inspect a single named part's invariants, tags, and sync status. */
  inspectPart(part: string): string;
  /** Return revision & render/export staleness status. */
  syncStatus(): FormionSyncStatus;
  /** Run deterministic Layer A geometric craftsmanship lint & assembly contact graph. */
  lint(opts?: { includeRawBox?: boolean }): FormionLintReport;
  /** Copy-on-write snapshot control: `checkpoint`, `rollback`, `undo`, or `reset`. */
  tx(action: "checkpoint" | "rollback" | "undo" | "reset", tag?: string): string;
  /** Export a part to `.glb`, `.step`, `.3mf`, `.stl`, `.obj`, `.svg`, or `.png` bytes. */
  exportBytes(format: FormionExportFormat, opts?: { part?: string; size?: number; view?: FormionRenderView | string }): Uint8Array;
  /** Export all named scene parts as bytes (`.glb` default; also `.obj`, `.3mf`, `.stl`, `.step`, `.svg`, `.png`). */
  exportSceneBytes(format?: FormionExportFormat): Uint8Array;
  /** Render a studio, diagnostic, or storyboard PNG preview of all named scene parts combined. */
  exportScenePngBytes(size?: number, view?: FormionView | string): Uint8Array;
  /** Render a named view (`quad|front|back|right|left|top|iso|wire|section[:x|y|z]|scale|anim[:clip[:cam]]|anim@<t>`) PNG for a part or the full scene. */
  exportViewPngBytes(opts?: {
    part?: string;
    size?: number;
    view?: FormionView | string;
    scene?: boolean;
    markRendered?: boolean;
  }): Uint8Array;
  /** Freeze this session's scene at animation timestamp `time` (seconds) along `clip` (or first clip). */
  poseAt(time: number, clip?: string): string;
  /** Whether the loaded WASM module supports deferred render-freshness tracking. */
  canMarkRendered(): boolean;
  /** Record that the current scene revision has been visually rendered (e.g. after writing a PNG). */
  markRendered(): void;
  /** Render a 1200x900 dimensioned SVG blueprint of all named scene parts combined. */
  exportSceneSvg(): string;
  /** Compute topological & spatial invariants for the current or named part. */
  invariants(part?: string): FormionInvariants;
  /** Compile (lazily cached) geometric features (planes, bores/bosses, symmetry, wall thickness). */
  features(part?: string): FormionFeaturesResult;
  /** Release this session's memory from the WASM heap. */
  free(): void;
}

/** Loaded Formion WebAssembly engine instance. */
export class FormionEngine {
  constructor(instance: WebAssembly.Instance, onTrap?: (() => void) | null);
  /** Return the compact language reference or formal GBNF grammar. */
  spec(opts?: EngineSpecOptions): string;
  /** Return an on-demand domain spec (`deform|curves|uv|normals|remesh|scene|assert|anim|stdlib`). */
  specTopic(topic: string): string;
  /** Create a new stateful modeling session. */
  createSession(): FormionSession;
}

/** Load and instantiate the Formion WASM engine (cached by default). */
export function loadFormion(wasmSource?: WasmSource, opts?: LoadFormionOptions): Promise<FormionEngine>;
/** One-shot helper: evaluate a script and return the parsed Observation. */
export function evalPipe(code: string, opts?: EvalOptions): Promise<FormionObservation>;
/** One-shot helper: evaluate a script and export binary bytes. */
export function exportMesh(
  code: string,
  format?: FormionExportFormat,
  opts?: ExportOptions
): Promise<Uint8Array>;
/** One-shot helper: evaluate a script and render a 4-view studio PNG. */
export function renderPng(code: string, size?: number, opts?: ExportOptions): Promise<Uint8Array>;
/** One-shot helper: evaluate a script and render a 1200x900 dimensioned SVG blueprint string. */
export function drawSvg(code: string, opts?: ExportOptions): Promise<string>;
/** Return the compact language reference or formal GBNF grammar. */
export function getSpec(opts?: SpecOptions): Promise<string>;
/** Return an on-demand domain spec (`deform|curves|uv|normals|remesh|scene|assert|anim|stdlib`). */
export function getSpecTopic(topic: string, opts?: TopicOptions): Promise<string>;
