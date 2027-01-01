const P = {
  search: <><circle cx="7" cy="7" r="4.25" /><path d="m10.2 10.2 3.3 3.3" /></>,
  back: <path d="M9.75 3.5 5.25 8l4.5 4.5" />,
  next: <path d="M6.25 3.5 10.75 8l-4.5 4.5" />,
  expand: <path d="M9.75 2.75h3.5v3.5M6.25 13.25h-3.5v-3.5M13 3 9.5 6.5M3 13l3.5-3.5" />,
  check: <path d="m3.25 8.5 3 3 6.5-7" />,
  bin: <path d="M2.75 4.25h10.5M6.25 4V2.75h3.5V4M4.25 4.5l.5 8.75h6.5l.5-8.75" />,
  sliders: <><path d="M2.5 5h6M12.5 5h1M2.5 11h1M7.5 11h6" /><circle cx="10.5" cy="5" r="1.75" /><circle cx="5.5" cy="11" r="1.75" /></>,
  close: <path d="m4 4 8 8M12 4l-8 8" />,
  credits: <><path d="M13.25 2.75 7.5 8.5M9 10 6 7c-2 0-2.75 1.25-2.75 2.75 0 1.25-.5 2-1.25 2.5 2 1.25 7 1.25 7-2.25Z" /></>,
  out: <path d="M6.5 3.25H3.25v9.5h9.5V9.5M9.5 2.75h3.75V6.5M13 3 7.75 8.25" />,
  screen: <><rect x="2" y="3" width="12" height="8" rx="1" /><path d="M5.75 13.5h4.5" /></>
}
export const Icon = ({ name }: { name: keyof typeof P }): React.JSX.Element => (
  <svg className="icon" viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{P[name]}</svg>
)
