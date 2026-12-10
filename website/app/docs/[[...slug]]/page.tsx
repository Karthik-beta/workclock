// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import type { Metadata } from 'next';
import { notFound } from 'next/navigation';
import { DocsBody, DocsDescription, DocsPage, DocsTitle } from 'fumadocs-ui/layouts/notebook/page';
import { createRelativeLink } from 'fumadocs-ui/mdx';
import { FeedbackLink } from '@/components/feedback-link';
import { getMDXComponents } from '@/components/mdx';
import { PageActions } from '@/components/page-actions';
import { AuthorCredit } from '@/components/site-footer';
import { pageMarkdownUrl } from '@/lib/llms';
import { pageImageUrl } from '@/lib/og';
import { siteUrl } from '@/lib/shared';
import { source } from '@/lib/source';
import { docStructuredData, faqFromMdx, jsonLdHtml } from '@/lib/structured-data';

export default async function Page(props: PageProps<'/docs/[[...slug]]'>) {
  const params = await props.params;
  const page = source.getPage(params.slug);
  if (!page) notFound();
  const MDX = page.data.body;
  return (
    <DocsPage toc={page.data.toc} full={page.data.full}>
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={jsonLdHtml(
          docStructuredData(
            { url: page.url, title: page.data.title, description: page.data.description },
            page.path === 'faq.mdx' ? faqFromMdx(page.path) : null,
          ),
        )}
      />
      <DocsTitle>{page.data.title}</DocsTitle>
      <DocsDescription className="mb-0">{page.data.description}</DocsDescription>
      <PageActions markdownPath={pageMarkdownUrl(page).slice(siteUrl.length)} />
      <DocsBody>
        <MDX components={getMDXComponents({ a: createRelativeLink(source, page) })} />
      </DocsBody>
      <FeedbackLink pageUrl={new URL(`.${page.url}/`, siteUrl).href} />
      <AuthorCredit className="text-ui text-text-2" />
    </DocsPage>
  );
}

export function generateStaticParams() {
  return source.generateParams();
}

export async function generateMetadata(props: PageProps<'/docs/[[...slug]]'>): Promise<Metadata> {
  const params = await props.params;
  const page = source.getPage(params.slug);
  if (!page) notFound();
  return {
    // The docs home's own title, "Overview", says nothing in search results.
    title: page.path === 'index.mdx'
        ? { absolute: 'workclock docs: business hours, SLAs and shifts in Rust, Python, JS' }
        : page.data.title,
    description: page.data.description,
    // trailingSlash is on, so the canonical needs the slash too
    alternates: { canonical: `${page.url}/`, types: { 'text/markdown': pageMarkdownUrl(page) } },
    openGraph: {
      title: page.data.title,
      description: page.data.description,
      images: { url: pageImageUrl(page), width: 1200, height: 630, alt: `workclock docs: ${page.data.title}` },
    },
  };
}
