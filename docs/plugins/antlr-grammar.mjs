const antlrGrammar = {
  name: "antlr",
  scopeName: "source.antlr",
  displayName: "ANTLR",
  aliases: ["g4"],
  patterns: [
    { include: "#comments" },
    { include: "#strings" },
    { include: "#actions" },
    { include: "#annotations" },
    { include: "#grammar-keywords" },
    { include: "#rule-modifiers" },
    { include: "#lexer-commands" },
    { include: "#rule-declarations" },
    { include: "#token-references" },
    { include: "#parser-references" },
    { include: "#labels" },
    { include: "#numbers" },
    { include: "#operators" },
  ],
  repository: {
    comments: {
      patterns: [
        {
          begin: "/\\*",
          end: "\\*/",
          name: "comment.block.antlr",
        },
        { match: "//.*$", name: "comment.line.double-slash.antlr" },
      ],
    },
    strings: {
      patterns: [
        {
          begin: "'",
          end: "'",
          name: "string.quoted.single.antlr",
          patterns: [{ match: "\\\\.", name: "constant.character.escape.antlr" }],
        },
        {
          begin: '"',
          end: '"',
          name: "string.quoted.double.antlr",
          patterns: [{ match: "\\\\.", name: "constant.character.escape.antlr" }],
        },
      ],
    },
    actions: {
      begin: "\\{",
      end: "\\}",
      name: "meta.block.antlr",
      patterns: [
        { include: "#comments" },
        { include: "#strings" },
        { match: "\\b(?:return|if|else|true|false|null)\\b", name: "keyword.control.antlr" },
      ],
    },
    annotations: {
      match: "(@)([a-zA-Z_][a-zA-Z_0-9]*)",
      captures: {
        1: { name: "punctuation.definition.annotation.antlr" },
        2: { name: "storage.type.annotation.antlr" },
      },
    },
    "grammar-keywords": {
      match: "\\b(?:lexer|parser|grammar)\\b",
      name: "keyword.declaration.grammar.antlr",
    },
    "rule-modifiers": {
      match: "\\b(?:fragment|returns|locals|throws|catch|finally|options|tokens|channels|mode|import|as|public|private|protected)\\b",
      name: "keyword.other.antlr",
    },
    "lexer-commands": {
      match: "\\b(?:skip|more|popMode|mode|pushMode|type|channel)\\b",
      name: "support.function.antlr",
    },
    "rule-declarations": {
      patterns: [
        {
          match: "\\b[A-Z][A-Z_0-9]*(?=\\s*:)" ,
          name: "entity.name.type.token.antlr",
        },
        {
          match: "\\b[a-z][a-zA-Z_0-9]*(?=\\s*:)" ,
          name: "entity.name.function.rule.antlr",
        },
      ],
    },
    "token-references": {
      match: "\\b[A-Z][A-Z_0-9]*\\b",
      name: "constant.other.symbol.antlr",
    },
    "parser-references": {
      match: "\\b[a-z][a-zA-Z_0-9]*\\b",
      name: "variable.other.rule-reference.antlr",
    },
    labels: {
      patterns: [
        { match: "\\$[a-zA-Z_][a-zA-Z_0-9]*", name: "variable.other.antlr" },
        { match: "#[a-zA-Z_][a-zA-Z_0-9]*", name: "entity.name.label.antlr" },
      ],
    },
    numbers: {
      match: "\\b\\d+\\b",
      name: "constant.numeric.antlr",
    },
    operators: {
      match: "->|\\+=|=|:|;|\\||\\?|\\*|\\+|~|\\.|,|\\(|\\)|\\[|\\]|\\{|\\}",
      name: "keyword.operator.antlr",
    },
  },
};

export default antlrGrammar;
