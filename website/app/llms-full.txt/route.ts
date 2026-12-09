// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { llmsFull } from '@/lib/llms';

export const dynamic = 'force-static';
export const revalidate = false;

export async function GET() {
  return new Response(await llmsFull(), {
    headers: { 'Content-Type': 'text/markdown; charset=utf-8' },
  });
}
