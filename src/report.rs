//! Render a report as Markdown or as a single self-contained HTML page.

use crate::Report;

/// Markdown for a terminal paste or a pull request comment.
#[must_use]
pub fn markdown(report: &Report) -> String {
    let mut out = String::new();
    out.push_str(&format!("# gitpulse: {}\n\n", report.repo));
    out.push_str(&format!(
        "{} commits from {} to {}{}, +{} / -{} lines, {} files touched, {} merge commit(s).\n\n",
        report.commits,
        report.first_commit,
        report.last_commit,
        report
            .since
            .as_ref()
            .map_or(String::new(), |s| format!(" (since {s})")),
        report.added,
        report.deleted,
        report.files_touched,
        report.merge_commits
    ));
    out.push_str(&format!(
        "**Bus factor: {}.** {} author(s) contributed.\n\n",
        report.bus_factor,
        report.authors.len()
    ));

    out.push_str("## Authors\n\n| author | commits | share | +lines | -lines |\n| --- | --- | --- | --- | --- |\n");
    for author in &report.authors {
        out.push_str(&format!(
            "| {} | {} | {:.0}% | {} | {} |\n",
            author.name,
            author.commits,
            author.share * 100.0,
            author.added,
            author.deleted
        ));
    }

    out.push_str("\n## Churn hotspots\n\n| file | commits | +lines | -lines | authors | top author |\n| --- | --- | --- | --- | --- | --- |\n");
    for file in &report.churn {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} ({:.0}%) |\n",
            file.path,
            file.commits,
            file.added,
            file.deleted,
            file.authors,
            file.top_author,
            file.top_author_share * 100.0
        ));
    }

    let silos: Vec<_> = report
        .churn
        .iter()
        .filter(|file| file.authors == 1 && file.commits >= 2)
        .collect();
    out.push_str("\n## Knowledge silos\n\n");
    if silos.is_empty() {
        out.push_str("No file in the top churn list has a single author.\n");
    } else {
        out.push_str("| file | commits | only author |\n| --- | --- | --- |\n");
        for file in silos {
            out.push_str(&format!(
                "| {} | {} | {} |\n",
                file.path, file.commits, file.top_author
            ));
        }
    }

    out.push_str("\n## Commits per month\n\n");
    let peak = report
        .commits_per_month
        .iter()
        .map(|(_, n)| *n)
        .max()
        .unwrap_or(1);
    for (month, count) in &report.commits_per_month {
        let width = (*count * 40) / peak.max(1);
        out.push_str(&format!("{month}  {:<40} {count}\n", "#".repeat(width)));
    }
    out
}

/// A single HTML file with no external assets.
#[must_use]
pub fn html(report: &Report) -> String {
    let mut out = String::from(
        "<!doctype html><meta charset=\"utf-8\"><title>gitpulse report</title><style>\
body{font-family:system-ui,sans-serif;max-width:52rem;margin:2.5rem auto;padding:0 1rem;color:#111}\
h1{margin-bottom:.2rem}h2{margin-top:2rem;border-bottom:1px solid #e5e7eb;padding-bottom:.2rem}\
table{border-collapse:collapse;width:100%;font-size:.92rem}th,td{text-align:left;padding:.35rem .5rem;border-bottom:1px solid #eee}\
th{color:#555;font-weight:600}.k{display:inline-block;margin:0 1.4rem .4rem 0}.k b{font-size:1.5rem;display:block}\
.warn{color:#b45309}.bar{background:#e5e7eb;height:.5rem;border-radius:2px;overflow:hidden}.bar i{display:block;background:#2563eb;height:100%}\
</style>",
    );
    out.push_str(&format!("<h1>gitpulse: {}</h1>", escape(&report.repo)));
    out.push_str(&format!(
        "<p>{} commits, {} to {}{}</p>",
        report.commits,
        escape(&report.first_commit),
        escape(&report.last_commit),
        report
            .since
            .as_ref()
            .map_or(String::new(), |s| format!(" (since {})", escape(s)))
    ));
    out.push_str("<div>");
    out.push_str(&format!(
        "<span class=\"k\"><b>{}</b>bus factor</span>",
        report.bus_factor
    ));
    out.push_str(&format!(
        "<span class=\"k\"><b>{}</b>authors</span>",
        report.authors.len()
    ));
    out.push_str(&format!(
        "<span class=\"k\"><b>{}</b>files</span>",
        report.files_touched
    ));
    out.push_str(&format!(
        "<span class=\"k\"><b>+{}</b>lines added</span>",
        report.added
    ));
    out.push_str(&format!(
        "<span class=\"k\"><b>-{}</b>lines deleted</span>",
        report.deleted
    ));
    out.push_str(&format!(
        "<span class=\"k\"><b>{}</b>merge commits</span>",
        report.merge_commits
    ));
    out.push_str("</div>");

    out.push_str("<h2>Authors</h2><table><tr><th>author</th><th>commits</th><th>share</th><th>+lines</th><th>-lines</th></tr>");
    for author in &report.authors {
        out.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><div class=\"bar\"><i style=\"width:{:.0}%\"></i></div>{:.0}%</td><td>{}</td><td>{}</td></tr>",
            escape(&author.name),
            author.commits,
            author.share * 100.0,
            author.share * 100.0,
            author.added,
            author.deleted
        ));
    }
    out.push_str("</table>");

    out.push_str("<h2>Churn hotspots</h2><table><tr><th>file</th><th>commits</th><th>+lines</th><th>-lines</th><th>authors</th><th>top author</th></tr>");
    for file in &report.churn {
        let silo = file.authors == 1 && file.commits >= 2;
        out.push_str(&format!(
            "<tr><td>{}{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{} ({:.0}%)</td></tr>",
            escape(&file.path),
            if silo { " <span class=\"warn\">silo</span>" } else { "" },
            file.commits,
            file.added,
            file.deleted,
            file.authors,
            escape(&file.top_author),
            file.top_author_share * 100.0
        ));
    }
    out.push_str("</table>");

    out.push_str("<h2>Commits per month</h2><table><tr><th>month</th><th>commits</th></tr>");
    let peak = report
        .commits_per_month
        .iter()
        .map(|(_, n)| *n)
        .max()
        .unwrap_or(1);
    for (month, count) in &report.commits_per_month {
        let width = (*count * 100) / peak.max(1);
        out.push_str(&format!(
            "<tr><td>{}</td><td><div class=\"bar\"><i style=\"width:{width}%\"></i></div>{count}</td></tr>",
            escape(month)
        ));
    }
    out.push_str("</table>");
    out
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
