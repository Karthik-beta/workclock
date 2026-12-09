// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// schema.org JSON-LD for search engines and answer engines. The author is the Person entity on
// karthik.nz, referenced by @id so all the sites form one graph.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { repoUrl, siteUrl } from './shared';

const author = {
  '@type': 'Person',
  '@id': 'https://karthik.nz/#person',
  name: 'Karthik Parameshwara',
  url: 'https://karthik.nz/',
};
const softwareId = `${siteUrl}#software`;
const websiteId = `${siteUrl}#website`;
const url = (p: string) => new URL(p, siteUrl).href;

export const siteStructuredData = (description: string) => ({
  '@context': 'https://schema.org',
  '@graph': [
    { '@type': 'WebSite', '@id': websiteId, url: siteUrl, name: 'workclock', description, publisher: author },
    {
      '@type': ['SoftwareApplication', 'SoftwareSourceCode'],
      '@id': softwareId,
      name: 'workclock',
      description,
      url: siteUrl,
      applicationCategory: 'DeveloperApplication',
      operatingSystem: 'Linux, macOS, Windows',
      programmingLanguage: ['Rust', 'Python', 'JavaScript'],
      codeRepository: repoUrl,
      license: 'https://opensource.org/licenses/MIT',
      isAccessibleForFree: true,
      offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
      author,
      sameAs: [
        repoUrl,
        'https://crates.io/crates/workclock',
        'https://pypi.org/project/workclock/',
        'https://www.npmjs.com/package/workclock',
      ],
    },
  ],
});

type DocPage = { url: string; title: string; description?: string };

export function docStructuredData(page: DocPage, faq: { q: string; a: string }[] | null) {
  const pageUrl = url(`${page.url}/`);
  const crumbs = [
    { name: 'workclock', item: siteUrl },
    { name: 'Docs', item: url('/docs/') },
    ...(page.url === '/docs' ? [] : [{ name: page.title, item: pageUrl }]),
  ];
  const graph: object[] = [
    {
      '@type': 'BreadcrumbList',
      itemListElement: crumbs.map((c, i) => ({ '@type': 'ListItem', position: i + 1, ...c })),
    },
    {
      '@type': 'TechArticle',
      '@id': `${pageUrl}#article`,
      headline: page.title,
      description: page.description,
      url: pageUrl,
      author,
      isPartOf: { '@id': websiteId },
      about: { '@id': softwareId },
    },
  ];
  if (faq?.length) {
    graph.push({
      '@type': 'FAQPage',
      url: pageUrl,
      mainEntity: faq.map(({ q, a }) => ({
        '@type': 'Question',
        name: q,
        acceptedAnswer: { '@type': 'Answer', text: a },
      })),
    });
  }
  return { '@context': 'https://schema.org', '@graph': graph };
}

/** Questions and plain-text answers from an MDX page built from <Accordion title="..."> blocks. */
export function faqFromMdx(file: string) {
  const mdx = readFileSync(path.join(process.cwd(), 'content/docs', file), 'utf8');
  return [...mdx.matchAll(/<Accordion title="([^"]+)"[^>]*>([\s\S]*?)<\/Accordion>/g)].map(([, q, body]) => ({
    q,
    a: body
      .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1') // links keep their text
      .replace(/[`*]/g, '')
      .replace(/\s+/g, ' ')
      .trim(),
  }));
}

export const jsonLdHtml = (data: object) => ({ __html: JSON.stringify(data).replace(/</g, '\\u003c') });
