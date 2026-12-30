package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import org.junit.jupiter.api.Test;

class VectorsTest {
    private final Vectors vectors = new Vectors(new File(System.getProperty("lunarlight.vectors")));

    @Test
    void everyPlaylistIsAnswered() {
        assertTrue(Answers.hls(vectors) > 100);
    }

    @Test
    void everyRangeIsAnswered() {
        assertTrue(Answers.http(vectors) > 0);
    }

    @Test
    void everyScheduleIsAnswered() {
        assertTrue(Answers.schedule(vectors) > 100);
    }

    @Test
    void everySecretIsAnswered() {
        assertTrue(Secrets.all(vectors) > 140);
    }

    @Test
    void everyHeaderIsShownAsItExpects() {
        assertTrue(Secrets.headers(vectors) > 200);
    }

    @Test
    void everyProblemIsAnswered() {
        assertTrue(Problems.all(vectors) > 100);
    }

    @Test
    void everyReportIsAnswered() {
        assertTrue(Doctors.all(vectors) > 10);
    }

    @Test
    void everyStatementIsAnswered() {
        assertTrue(Bank.all(vectors) > 100);
    }

    @Test
    void everyLanguageIsAnswered() {
        assertTrue(Languages.all(vectors) > 50);
    }

    @Test
    void everyEventIsAnswered() {
        assertTrue(Events.all(vectors) > 150);
    }

    @Test
    void everyConnectionIsJudged() {
        assertTrue(Outside.all(vectors) > 70);
    }

    @Test
    void everyRedactionIsAnswered() {
        assertTrue(Redactions.all(vectors) > 800);
    }

    @Test
    void everyTokenIsChecked() {
        assertTrue(Tokens.all(vectors) > 170);
    }

    @Test
    void everyDeliveryIsJudged() {
        assertTrue(Webhooks.all(vectors) > 300);
    }

    @Test
    void everyRecordingIsAnswered() {
        assertTrue(Recordings.all(vectors) > 90);
    }

    @Test
    void everyTraceIsAnswered() {
        assertTrue(Traces.all(vectors) > 130);
    }

    @Test
    void everyMessageIsAnswered() {
        assertTrue(Messages.all(vectors) > 30);
    }
}
