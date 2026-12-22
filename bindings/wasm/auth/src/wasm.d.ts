// A module a Worker imports, which its bundler compiles and uploads beside the script.
declare module '*.wasm' {
    const module: WebAssembly.Module;
    export default module;
}
