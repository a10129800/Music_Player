import React from 'react';
import { Disc3, Music2 } from 'lucide-react';

interface TrackCoverImageProps {
  coverUrl?: string | null;
  alt: string;
  isVirtualSingles?: boolean;
  className?: string;
  iconClassName?: string;
}

export const TrackCoverImage: React.FC<TrackCoverImageProps> = ({
  coverUrl,
  alt,
  isVirtualSingles = false,
  className = 'w-full h-full object-cover',
  iconClassName = 'w-10 h-10',
}) => {
  if (coverUrl) {
    return <img src={coverUrl} alt={alt} loading="lazy" className={className} />;
  }

  return (
    <div
      className={`w-full h-full flex items-center justify-center ${
        isVirtualSingles
          ? 'bg-gradient-to-br from-violet-900/40 via-slate-900 to-slate-950 text-violet-300'
          : 'bg-gradient-to-br from-indigo-900/30 via-slate-900 to-slate-950 text-indigo-400/70'
      }`}
    >
      {isVirtualSingles ? (
        <Music2 className={`${iconClassName} opacity-80`} />
      ) : (
        <Disc3 className={`${iconClassName} opacity-60`} />
      )}
    </div>
  );
};
