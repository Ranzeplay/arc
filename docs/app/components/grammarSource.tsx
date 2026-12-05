import fs from "node:fs";
import path from "node:path";
import { docThemes, getDocHighlighter } from "../../plugins/shiki-config.mjs";

type GrammarFile = "ArcSourceCodeLexer.g4" | "ArcSourceCodeParser.g4";

export default async function GrammarSource({ file }: { file: GrammarFile }) {
  const grammarPath = path.join(process.cwd(), "..", "src", "grammar", file);
  const source = fs.readFileSync(grammarPath, "utf8");
  const highlighter = await getDocHighlighter();
  const html = highlighter.codeToHtml(source, {
    lang: "antlr",
    themes: docThemes,
    defaultColor: false,
  });

  return (
    <div
      className="overflow-auto text-sm"
      // biome-ignore lint/security/noDangerouslySetInnerHtml: Shiki generates escaped, tokenized HTML from repository grammar source.
      dangerouslySetInnerHTML={{ __html: html }}
    />
  );
}
