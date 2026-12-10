/**
 * formion-core/workerd — Zero-boilerplate Cloudflare Workers entrypoint.
 *
 * Selected automatically via the `workerd` export condition in package.json.
 * Statically imports `../wasm/formion.wasm` (matching Wrangler's default `.wasm`
 * CompiledWasm bundling rule) so `evalPipe`, `exportMesh`, `renderPng`,
 * `drawSvg`, `getSpec`, and `loadFormion()` work with zero setup.
 */

import formionWasm from "../wasm/formion.wasm";
import { _setDefaultWasmModule } from "./edge.mjs";

_setDefaultWasmModule(formionWasm);

export {
  FormionEngine,
  FormionSession,
  loadFormion,
  evalPipe,
  exportMesh,
  renderPng,
  drawSvg,
  getSpec,
  getSpecTopic,
} from "./edge.mjs";
