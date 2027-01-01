// Wrangler imports a `.wasm` file as a compiled module, not as its exports.
declare module "sorcery-engine-wasm/sorcery_engine_wasm_bg.wasm" {
  const module: WebAssembly.Module;
  export default module;
}
