import { bundledLanguages, getSingletonHighlighter } from "shiki";
import antlrGrammar from "./antlr-grammar.mjs";

export const docThemes = {
  light: "vitesse-light",
  dark: "vitesse-dark",
};

export const docLanguages = [...Object.keys(bundledLanguages), antlrGrammar];

export function getDocHighlighter() {
  return getSingletonHighlighter({
    themes: Object.values(docThemes),
    langs: docLanguages,
  });
}
