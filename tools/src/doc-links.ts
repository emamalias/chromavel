// Markdown link and anchor check (T-0017). Every relative link must point to an
// existing file or directory, and every `#fragment` on a link to a Markdown file
// must match a heading anchor as GitHub generates it.
//
// Usage: node tools/src/doc-links.ts <file-or-directory>...

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { argv, cwd, exit } from "node:process";

/** A link that does not resolve. */
export interface BrokenLink {
  /** File containing the link, relative to the repository root. */
  file: string;
  /** 1-based line of the link. */
  line: number;
  target: string;
  reason: string;
}

/** A link target found in a Markdown source, with its 1-based line. */
export interface LinkRef {
  target: string;
  line: number;
}

const FENCE = /^\s{0,3}(`{3,}|~{3,})/;
const INLINE_LINK = /!?\[(?:[^\]\\]|\\.)*\]\(\s*<?([^)\s>]*)>?(?:\s+"[^"]*")?\s*\)/g;
const REFERENCE_DEFINITION = /^\s{0,3}\[[^\]]+\]:\s*<?(\S+?)>?(?:\s+"[^"]*")?\s*$/;
const HTML_ANCHOR = /<a\s+(?:[^>]*\s)?(?:id|name)="([^"]+)"/g;
const HEADING = /^\s{0,3}#{1,6}\s+(.*?)(?:\s+#+)?\s*$/;
const SCHEME = /^[a-z][a-z0-9+.-]*:/i;

/** Splits Markdown into lines, blanking fenced code blocks and inline code so links in them are ignored. */
function proseLines(markdown: string): string[] {
  let fence: string | undefined;
  return markdown.split(/\r?\n/).map((line) => {
    const marker = FENCE.exec(line)?.[1];
    if (fence !== undefined) {
      if (marker?.startsWith(fence)) {
        fence = undefined;
      }
      return "";
    }
    if (marker !== undefined) {
      fence = marker;
      return "";
    }
    return line;
  });
}

function withoutInlineCode(line: string): string {
  return line.replace(/`[^`]*`/g, (code) => " ".repeat(code.length));
}

/** Returns every link target in a Markdown document, outside code. */
export function extractLinks(markdown: string): LinkRef[] {
  const links: LinkRef[] = [];
  proseLines(markdown).forEach((line, index) => {
    const text = withoutInlineCode(line);
    for (const match of text.matchAll(INLINE_LINK)) {
      links.push({ target: match[1] ?? "", line: index + 1 });
    }
    const definition = REFERENCE_DEFINITION.exec(text)?.[1];
    if (definition !== undefined) {
      links.push({ target: definition, line: index + 1 });
    }
  });
  return links;
}

/** Converts heading text to its GitHub anchor, without the suffix GitHub adds to duplicates. */
export function slugify(heading: string): string {
  return heading
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1") // links and images keep their text
    .replace(/`([^`]*)`/g, "$1") // inline code keeps its text
    .replace(/<[^>]+>/g, "") // inline HTML
    .replace(/(\*{1,3}|_{1,3})(\S(?:.*?\S)?)\1/g, "$2") // emphasis markers
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, "")
    .replace(/ /g, "-");
}

/** Returns every anchor a Markdown document defines: headings (with GitHub's `-n` suffixes) and HTML ids. */
export function extractAnchors(markdown: string): Set<string> {
  const anchors = new Set<string>();
  const seen = new Map<string, number>();
  for (const line of proseLines(markdown)) {
    const heading = HEADING.exec(line)?.[1];
    if (heading !== undefined) {
      const base = slugify(heading);
      const count = seen.get(base) ?? 0;
      seen.set(base, count + 1);
      anchors.add(count === 0 ? base : `${base}-${String(count)}`);
    }
    for (const match of line.matchAll(HTML_ANCHOR)) {
      if (match[1] !== undefined) {
        anchors.add(match[1]);
      }
    }
  }
  return anchors;
}

/** Lists Markdown files under the given files or directories, skipping `node_modules`. */
export function markdownFiles(paths: readonly string[]): string[] {
  const files: string[] = [];
  const visit = (path: string): void => {
    if (statSync(path).isDirectory()) {
      for (const entry of readdirSync(path).sort()) {
        if (entry !== "node_modules") {
          visit(join(path, entry));
        }
      }
    } else if (path.endsWith(".md")) {
      files.push(path);
    }
  };
  paths.forEach(visit);
  return files;
}

/** Checks every relative link in the given Markdown files. External links are not checked. */
export function checkLinks(files: readonly string[], root: string): BrokenLink[] {
  const anchorCache = new Map<string, Set<string>>();
  const anchorsOf = (path: string): Set<string> => {
    let anchors = anchorCache.get(path);
    if (anchors === undefined) {
      anchors = extractAnchors(readFileSync(path, "utf8"));
      anchorCache.set(path, anchors);
    }
    return anchors;
  };

  const broken: BrokenLink[] = [];
  for (const file of files) {
    for (const { target, line } of extractLinks(readFileSync(file, "utf8"))) {
      const report = (reason: string): void => {
        broken.push({ file: relative(root, file), line, target, reason });
      };
      if (target === "") {
        report("empty link target");
        continue;
      }
      if (SCHEME.test(target) || target.startsWith("//")) {
        continue;
      }
      const hashAt = target.indexOf("#");
      const pathPart = hashAt === -1 ? target : target.slice(0, hashAt);
      const fragment = hashAt === -1 ? "" : decodeURIComponent(target.slice(hashAt + 1));
      const base = pathPart.startsWith("/") ? root : dirname(file);
      const resolved =
        pathPart === "" ? file : resolve(base, decodeURIComponent(pathPart.replace(/^\/+/, "")));
      if (!existsSync(resolved)) {
        report("file not found");
      } else if (
        fragment !== "" &&
        resolved.endsWith(".md") &&
        !anchorsOf(resolved).has(fragment)
      ) {
        report("anchor not found");
      }
    }
  }
  return broken;
}

if (import.meta.main) {
  const root = cwd();
  const files = markdownFiles(argv.slice(2));
  const broken = checkLinks(files, root);
  for (const link of broken) {
    console.error(`${link.file}:${String(link.line)}: ${link.reason}: ${link.target}`);
  }
  console.error(
    `Checked ${String(files.length)} Markdown files: ${String(broken.length)} broken links.`,
  );
  exit(broken.length === 0 ? 0 : 1);
}
