import cp from "node:child_process";
import path from "node:path";
import createMDX from "@next/mdx";
import type { NextConfig } from "next";
import { docLanguages, docThemes } from "./plugins/shiki-config.mjs";

const nextConfig: NextConfig = {
  output: "export",
  turbopack: {
    root: path.resolve(__dirname),
  },
  experimental: {
    // Cached module IDs can retain a previously inferred workspace root.
    turbopackFileSystemCacheForDev: false,
  },
  pageExtensions: ["js", "jsx", "md", "mdx", "ts", "tsx"],
  env: {
    NEXT_PUBLIC_COMMIT_HASH: cp
      .execSync("git rev-parse --short HEAD")
      .toString()
      .trim(),
    NEXT_PUBLIC_BUILD_TIME: new Date().toUTCString(),
    NEXT_PUBLIC_COPYRIGHT_YEAR: new Date().getFullYear().toString(),
    NEXT_PUBLIC_NODE_ENV: process.env.NODE_ENV || "development",
  },
};

const withMDX = createMDX({
  options: {
    remarkPlugins: [
      "remark-gfm",
      "remark-frontmatter",
      "remark-mdx-frontmatter",
      "remark-math",
    ],
    rehypePlugins: [
      path.resolve("./plugins/rehype-arc.mjs"),
      [
        "@shikijs/rehype",
        {
          themes: docThemes,
          langs: docLanguages,
          defaultColor: false,
        },
      ],
      "rehype-slug",
      ["rehype-katex", { strict: true, throwOnError: true }],
      "@stefanprobst/rehype-extract-toc",
      "@stefanprobst/rehype-extract-toc/mdx",
    ],
  },
  extension: /\.(md|mdx)$/,
});

// Merge MDX config with Next.js config
export default withMDX(nextConfig);
