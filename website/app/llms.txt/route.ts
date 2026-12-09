// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { llmsIndex } from '@/lib/llms';

export const dynamic = 'force-static';
export const revalidate = false;

export function GET() {
  return new Response(llmsIndex(), { headers: { 'Content-Type': 'text/markdown; charset=utf-8' } });
}
