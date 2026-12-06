// TypeScript program to generate a word frequency report


const sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";


function cleanWord(word: string): string {
    return word.toLowerCase().replace(/^[.,;]+|[.,;]+$/g, '');
}


function generateReport(sentence: string): string {
    const words = sentence.split(' ').map(cleanWord).filter(word => word.length > 0);
    const wordCounts: Record<string, number> = {};


    for (const word of words) {
        wordCounts[word] = (wordCounts[word] || 0) + 1;
    }


    const distinctCount = Object.keys(wordCounts).length;
    const sortedWords = Object.entries(wordCounts)
        .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));


    let report = `words ${words.length}\ndistinct ${distinctCount}`;


    for (let i = 0; i < Math.min(3, sortedWords.length); i++) {
        const [word, count] = sortedWords[i];
        report += `\ntop ${word} ${count}`;
    }


    return report;
}


console.log(generateReport(sentence));
