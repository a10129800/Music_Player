import React from 'react';
import { ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight } from 'lucide-react';

interface PaginationBarProps {
  total: number;
  offset: number;
  limit: number;
  onPageChange: (nextOffset: number) => void;
  disabled?: boolean;
  labels?: {
    totalItems?: string;
    firstPage?: string;
    prevPage?: string;
    nextPage?: string;
    lastPage?: string;
    pageSummary?: (page: number, totalPages: number) => string;
  };
}

export const PaginationBar: React.FC<PaginationBarProps> = ({
  total,
  offset,
  limit,
  onPageChange,
  disabled = false,
  labels,
}) => {
  if (total <= 0) {
    return null;
  }

  const safeLimit = Math.max(1, limit);
  const totalPages = Math.max(1, Math.ceil(total / safeLimit));
  const safeOffset = Math.min(Math.max(0, offset), (totalPages - 1) * safeLimit);
  const currentPage = Math.min(totalPages, Math.floor(safeOffset / safeLimit) + 1);
  const canPrev = !disabled && currentPage > 1;
  const canNext = !disabled && currentPage < totalPages;

  const goToPage = (page: number) => {
    const clampedPage = Math.min(totalPages, Math.max(1, page));
    onPageChange((clampedPage - 1) * safeLimit);
  };

  return (
    <div className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 bg-slate-900/80 border border-slate-800/80 rounded-2xl text-xs text-slate-300 shrink-0">
      <div className="font-mono text-slate-400">
        {labels?.totalItems ?? `共 ${total} 項`}
      </div>

      <div className="flex items-center gap-1.5">
        <button
          type="button"
          onClick={() => goToPage(1)}
          disabled={!canPrev}
          title={labels?.firstPage ?? '第一頁'}
          className="p-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-300 hover:text-white hover:border-slate-700 disabled:opacity-40 disabled:pointer-events-none transition"
        >
          <ChevronsLeft className="w-4 h-4" />
        </button>
        <button
          type="button"
          onClick={() => goToPage(currentPage - 1)}
          disabled={!canPrev}
          title={labels?.prevPage ?? '上一頁'}
          className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-300 hover:text-white hover:border-slate-700 disabled:opacity-40 disabled:pointer-events-none transition"
        >
          <ChevronLeft className="w-3.5 h-3.5" />
          <span>{labels?.prevPage ?? '上一頁'}</span>
        </button>

        <span className="px-3 py-1 font-mono text-slate-200 bg-slate-950/60 border border-slate-800/80 rounded-lg">
          {labels?.pageSummary
            ? labels.pageSummary(currentPage, totalPages)
            : `${currentPage} / ${totalPages}`}
        </span>

        <button
          type="button"
          onClick={() => goToPage(currentPage + 1)}
          disabled={!canNext}
          title={labels?.nextPage ?? '下一頁'}
          className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-300 hover:text-white hover:border-slate-700 disabled:opacity-40 disabled:pointer-events-none transition"
        >
          <span>{labels?.nextPage ?? '下一頁'}</span>
          <ChevronRight className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          onClick={() => goToPage(totalPages)}
          disabled={!canNext}
          title={labels?.lastPage ?? '最後一頁'}
          className="p-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-300 hover:text-white hover:border-slate-700 disabled:opacity-40 disabled:pointer-events-none transition"
        >
          <ChevronsRight className="w-4 h-4" />
        </button>
      </div>
    </div>
  );
};
