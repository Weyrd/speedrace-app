export function ClockText({ text }: { text: string }) {
  return [...text].map((char, index) =>
    /\d/.test(char) ? (
      <span key={index} className="inline-block w-[1ch] text-center">
        {char}
      </span>
    ) : (
      <span key={index}>{char}</span>
    ),
  );
}
