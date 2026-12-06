const sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";


function cleanWord(word: string): string {
    return word.toLowerCase().replace(/^[.,;]+|[.,;]+$/g, '');
}


function generateReport(sentence: string): string {
    const words = sentence.split(' ').map(cleanWord).filter(word => word.length > 0);
    const wordCounts = new Map<string, number>();


    for (const word of words) {
        wordCounts.set(word, (wordCounts.get(word) || 0) + 1);
    }


    const sortedWords = Array.from(wordCounts.entries())
        .sort((a, b) => {
            if (b[1] !== a[1]) return b[1] - a[1];
            return a[0].localeCompare(b[0]);
        });


    let report = `words ${words.length}\n`;
    report += `distinct ${sortedWords.length}\n`;


    for (let i = 0; i < Math.min(3, sortedWords.length); i++) {
        const [word, count] = sortedWords[i];
        report += `top ${word} ${count}\n`;
    }


    return report.trim();
}


console.log(generateReport(sentence));
