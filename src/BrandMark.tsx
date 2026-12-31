export function BrandMark({
  size = 20,
  className = "",
}: {
  size?: number;
  className?: string;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
      className={`shrink-0 pointer-events-none ${className}`}
    >
      <circle cx="12" cy="12" r="4.6" fill="var(--accent-soft)" />
      <path
        d="M5.78 18.22A8.8 8.8 0 0 1 14.28 3.5"
        stroke="var(--text-primary)"
        strokeOpacity="0.42"
        strokeWidth="1.75"
        strokeLinecap="round"
      />
      <path
        d="M20.66 10.47A8.8 8.8 0 0 1 9.72 20.5"
        stroke="var(--text-primary)"
        strokeOpacity="0.42"
        strokeWidth="1.75"
        strokeLinecap="round"
      />
      <path
        d="M15.32 16.25A5.4 5.4 0 1 1 16.25 8.68"
        stroke="var(--text-primary)"
        strokeWidth="1.95"
        strokeLinecap="round"
      />
      <circle cx="12" cy="12" r="2.45" fill="var(--accent)" />
      <circle cx="18.2" cy="5.8" r="1.55" fill="var(--accent)" />
    </svg>
  );
}
