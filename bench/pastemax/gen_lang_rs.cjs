// Generates src/core/pastemax_lang.rs from PasteMax's bundled languageUtils.
// Usage: node gen_lang_rs.cjs <pm_lang.cjs> <out.rs>
const fs = require('fs');
const vm = require('vm');
const [bundle, out] = process.argv.slice(2);
const src = fs.readFileSync(bundle, 'utf8') +
  '\n;globalThis.__maps = { NO_EXTENSION_MAP, COMPOUND_EXT_MAP, EXTENSION_MAP, LLM_LANGUAGE_MAP };';
const ctx = { module: { exports: {} }, exports: {}, require, globalThis: {} };
ctx.globalThis = ctx;
vm.runInNewContext(src, ctx);
const m = ctx.__maps;
const esc = (s) => JSON.stringify(s); // valid Rust string literal for these ASCII keys
const table = (name, obj, doc) =>
  `/// ${doc}\npub const ${name}: &[(&str, &str)] = &[\n` +
  Object.entries(obj).map(([k, v]) => `    (${esc(k)}, ${esc(v)}),`).join('\n') + '\n];\n';
const rs = `//! Language table of PasteMax \`src/utils/languageUtils.ts\`, generated verbatim
//! (keys and order preserved) so the "PasteMax classic" output matches PasteMax exactly.
//! Regenerate from the PasteMax sources instead of editing by hand.

${table('NO_EXTENSION', m.NO_EXTENSION_MAP, 'Exact file names without a dot (case-sensitive lookup).')}
${table('COMPOUND', m.COMPOUND_EXT_MAP, 'Compound extensions and special names, checked in this order.')}
${table('EXTENSION', m.EXTENSION_MAP, 'Last extension to language.')}
${table('LLM', m.LLM_LANGUAGE_MAP, 'Final normalisation applied to every result.')}
fn get(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

fn llm(language: &str) -> String {
    get(LLM, &language.to_lowercase())
        .map(str::to_string)
        .unwrap_or_else(|| language.to_string())
}

/// PasteMax \`getLanguageFromFilename\`, ported line for line.
pub fn for_filename(filename: &str) -> String {
    let lower = filename.to_lowercase();
    if !lower.contains('.') {
        return llm(get(NO_EXTENSION, filename).unwrap_or("text"));
    }
    if let Some(lang) = get(COMPOUND, &lower) {
        return llm(lang);
    }
    for (ext, lang) in COMPOUND {
        if lower.ends_with(&ext.to_lowercase()) {
            return llm(lang);
        }
    }
    let extension = lower.rsplit('.').next().unwrap_or_default();
    let language = get(EXTENSION, extension).map(str::to_string).unwrap_or_else(|| {
        if extension.is_empty() { "text".to_string() } else { extension.to_string() }
    });
    llm(&language)
}
`;
fs.writeFileSync(out, rs);
console.log('entries:', Object.keys(m.NO_EXTENSION_MAP).length, Object.keys(m.COMPOUND_EXT_MAP).length,
  Object.keys(m.EXTENSION_MAP).length, Object.keys(m.LLM_LANGUAGE_MAP).length);
