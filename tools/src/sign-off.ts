// DCO sign-off check (T-0018, ADR-021). Every non-merge commit in the range must
// carry a `Signed-off-by:` trailer whose email matches the commit author's.
//
// Usage: node tools/src/sign-off.ts <base>..<head>

import { execFileSync } from "node:child_process";
import { argv, exit } from "node:process";

/** A commit as the check sees it. */
export interface Commit {
  sha: string;
  authorEmail: string;
  /** The full commit message. */
  message: string;
}

const SIGN_OFF = /^Signed-off-by:\s*.+?<([^>]+)>\s*$/gim;

/** Returns the commits that lack a sign-off by their author. */
export function unsignedCommits(commits: readonly Commit[]): Commit[] {
  return commits.filter((commit) => {
    const emails = [...commit.message.matchAll(SIGN_OFF)].map((m) => (m[1] ?? "").toLowerCase());
    return !emails.includes(commit.authorEmail.toLowerCase());
  });
}

/** Parses `git log --format=%H%x00%ae%x00%B%x1e` output. */
export function parseLog(log: string): Commit[] {
  return log
    .split("\x1e")
    .map((record) => record.replace(/^\n/, ""))
    .filter((record) => record !== "")
    .map((record) => {
      const [sha = "", authorEmail = "", message = ""] = record.split("\x00");
      return { sha, authorEmail, message };
    });
}

if (import.meta.main) {
  const range = argv[2];
  if (range === undefined) {
    console.error("usage: node tools/src/sign-off.ts <base>..<head>");
    exit(2);
  }
  const log = execFileSync("git", ["log", "--no-merges", "--format=%H%x00%ae%x00%B%x1e", range], {
    encoding: "utf8",
  });
  const commits = parseLog(log);
  const unsigned = unsignedCommits(commits);
  for (const commit of unsigned) {
    console.error(
      `${commit.sha.slice(0, 12)}: no "Signed-off-by:" line for the author <${commit.authorEmail}>`,
    );
  }
  if (unsigned.length > 0) {
    console.error(
      'Sign off each commit with "git commit -s" (Developer Certificate of Origin, ADR-021).',
    );
    console.error(
      "To fix existing commits: git rebase --signoff <base>, then force-push the branch.",
    );
  }
  console.error(
    `Checked ${String(commits.length)} commits: ${String(unsigned.length)} without sign-off.`,
  );
  exit(unsigned.length === 0 ? 0 : 1);
}
