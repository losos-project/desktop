# Ollama with Vulkan (../modules/assistant.nix), built without the network.
# The llama.cpp in it compiles shaderc from sources that CMake downloads,
# which Nix's sandbox refuses. This points it at nixpkgs' sources of shaderc
# and the three libraries it takes, as nixpkgs does for its own llama-cpp.
{
  ollama-vulkan,
  runCommand,
  python3,
  shaderc,
  glslang,
  spirv-tools,
  spirv-headers,
}:
let
  sources = runCommand "ollama-shaderc-sources" { } ''
    cp -r --no-preserve=mode ${shaderc.src} $out
    ln -s ${glslang.src} $out/third_party/glslang
    ln -s ${spirv-tools.src} $out/third_party/spirv-tools
    ln -s ${spirv-headers.src} $out/third_party/spirv-headers
  '';
in
ollama-vulkan.overrideAttrs (old: {
  # shaderc's build writes sources with it.
  nativeBuildInputs = old.nativeBuildInputs ++ [ python3 ];
  postPatch = old.postPatch + ''
    substituteInPlace $TMPDIR/llama-cpp-src/ggml/src/ggml-vulkan/cmake/shaderc.cmake \
      --replace-fail 'GGML_VULKAN_SHADERC_SOURCE_DIR ""' \
        'GGML_VULKAN_SHADERC_SOURCE_DIR "${sources}"'
  '';
})
