# Basalt: Stand der 100 Verbesserungen

Stand 1. Januar 2027, App-Fassung 2.2. Die Liste stammt aus dem Bericht „Bessere Tageslog App“.

**67 umgesetzt, 17 in abgewandelter Form, 16 bewusst offen, dazu 18 weitere in 2.1 und 13 in 2.2.**

## Neu in 2.2

- Notizen am Handy lesen und durchsuchen, auch ohne Netz; am PC nach Bereichen freizugeben, anfangs aus
- Notizen am Handy ergänzen und neu anlegen
- Aufgaben umbenennen
- Neue Aufgaben gezielt in eine Notiz legen
- Mehrere Aufgaben auf einen beliebigen Tag legen
- Übungen mit Verlauf und Bestwert aus Zeilen wie „Bankdrücken 82,5 kg 3x5“
- Zweites Widget mit vier Knöpfen zum Loggen
- Angefangener Text übersteht auch das Beenden der App
- Der Wochenrückblick nennt die nächste Frist
- Halb so hohe Eingabeblätter
- PC: Rechtsklick auf der Heute-Seite zum Erledigen, Auslassen und Verschieben
- PC: Logs mit Rechtsklick ändern und löschen
- Aufgaben und Fristen aus vertraulichen Notizen fehlen jetzt auch unter „Heute“

## Dazu gebaut

- Logs ändern: Text, Uhrzeit und Art
- Logs löschen
- Logs durchsuchen und nach Art filtern
- Gewicht mit Plus und Minus in 0,1-Schritten
- Markierter Text in jeder App: „In Basalt loggen“
- Wochenleiste: ein Tipp zeigt den Plan des Tages
- Herunterziehen gleicht sofort ab
- Das Nächste steht groß oben und lässt sich mit einem Tipp erledigen
- Vergangene Termine treten zurück
- Ist alles erledigt, steht dort, was morgen zuerst kommt
- Gewichtskurve für 4 Wochen, 3 Monate oder alles
- Inhalt in der App-Übersicht verbergen
- Aufgaben mit Telekom, BNetzA oder FTK bleiben am PC
- Der PC gleicht alle 4 statt 30 Sekunden ab, solange die App offen ist
- Basalt am PC zeigt, wann das Handy zuletzt da war
- Ausgelassenes ist auch am PC und für Claude sichtbar
- Die Morgenmeldung nennt Fristen 7, 3 und 1 Tag vorher
- Neue Fassungen gehen mit einem Befehl online: relay\hochladen.ps1

## Umgesetzt

- 1. Karten durch schlichte Zeilen unter Abschnittsüberschriften ersetzen, weil Abstand und Überschriften einfacher ordnen (Material).
- 3. Mit fünf Schriftstilen auskommen und nichts unter 12 sp setzen; kein Produkt braucht alle Stile (Material).
- 4. Eine Akzentfarbe festlegen und Rot nur für eine verstrichene echte Frist benutzen, damit Rot seine Bedeutung behält.
- 6. In der Heute-Zahl nur heutige Aufgaben zählen, weil eine vermischte Zahl abschreckt (ClickUp-Forum).
- 7. Erledigtes eingeklappt ans Ende stellen („Erledigt · 5“) und dort wieder aufhebbar machen, wie bei Google Tasks (TasksBoard).
- 9. Die untere Leiste auf drei bis fünf Ziele mit immer sichtbarer, kurzer Beschriftung begrenzen (Material).
- 10. Höchstens einen Plus-Knopf pro Bildschirm zeigen und der Liste unten Platz lassen, damit er nichts verdeckt (Material).
- 11. Eingabe, Verschieben und Zeilenaktionen als Blatt von unten öffnen, das sich per Zurück oder Wischen schließt (Material).
- 12. „Lädt“, „nichts geplant“, „alles erledigt“ und „Fehler“ klar unterscheiden und nie vorschnell „leer“ melden (Nielsen Norman Group).
- 15. Ein einziges schlankes Eingabeblatt für Plus-Knopf, Widget, Kachel und Teilen bauen, damit nur eine Stelle gepflegt wird.
- 16. Zuerst Eingabefeld und Tastatur zeigen und alles andere danach laden, weil langsamer Start die Kernklage an Obsidian war (Obsidian-Forum, 2023).
- 17. Deutsche Zeitangaben wie „gestern“, „in 3 Tagen“, „12.1.“ und „18:30“ mit eigenen Regeln und Testsätzen erkennen (Todoist als Vorbild).
- 18. Erkanntes als Chips anzeigen und per Tipp wieder in normalen Text verwandeln, weil jede Erkennung sich irrt (Todoist).
- 20. Die letzten fünf bis acht Einträge als Chips anbieten: tippen loggt erneut, lange drücken öffnet zum Ändern.
- 21. Drei Vorschläge passend zu Uhrzeit und Wochentag zeigen, gezählt aus deinen eigenen Einträgen und ganz ohne KI.
- 24. Sofort speichern und löschen und danach „Rückgängig“ anbieten, statt vorher zu fragen (Android).
- 25. Bei mehrzeilig eingefügtem Text fragen, ob daraus ein Eintrag oder mehrere werden (Todoist zerlegt Text ebenfalls).
- 27. Eine Stoppuhr anbieten, die als Benachrichtigung läuft und in einer vorausgefüllten Logzeile endet; Google nennt Training als passenden Fall (Android).
- 28. Beim Timer die Startzeit speichern statt Sekunden zu zählen und nach etwa drei Stunden „Läuft das noch?“ fragen.
- 29. „Tag“ (wann ich es mache) und „Frist“ (wann es fertig sein muss) als zwei Felder führen, damit nur eine verpasste Frist als zu spät gilt (Cultured Code).
- 31. Überfälliges auch einzeln verschiebbar machen, neueste zuerst und anfangs nur drei Zeilen (ClickUp-Forum).
- 32. Nach rechts wischen für erledigt, nach links für morgen, nie zum Löschen, und dieselben Aktionen beim Antippen anbieten (Material verlangt einen zweiten Weg).
- 33. Ein Datumsblatt mit Heute, Morgen, Wochenende, nächstem Montag und „Ohne Datum“ bauen, jeweils mit Wochentag (Nutzerwunsch im Obsidian-Forum).
- 34. Beim Schließen der Datumsauswahl nichts ändern und „Datum entfernen“ als eigenen Knopf führen; Todoist löschte hier durch einen Fehler Termine (Änderungen 2026).
- 35. Verschobene Wiederholungen auf den nächsten Termin nach heute setzen, damit sich nie mehrere Kopien stapeln (Todoist).
- 36. Mehrere Aufgaben per langem Druck auswählen und gemeinsam erledigen, verschieben oder zuordnen (Todoist).
- 37. Bereichsfilter und Volltextsuche ergänzen, weil Nutzer einer ähnlichen Obsidian-App beides wünschten (Obsidian-Forum).
- 38. Auf „Heute“ fällige und geplante Aufgaben zeigen und „N Aufgaben ohne Datum“ melden, statt leer zu bleiben (Obsidian-Forum).
- 40. Vor jedem Schreiben die Zeile anhand ihres Inhalts neu suchen und bei fremden Änderungen mit Hinweis abbrechen, weil Datenverlust der schlimmste Fehler wäre.
- 42. Wochenziele wie „3-mal pro Woche“ mit ein bis zwei automatischen Reservetagen anbieten, weil Reserven nach Aussetzern beim Dranbleiben halfen (Sharif & Shu); eine kleine Wiederholung fand keinen klaren Vorteil (Utrecht).
- 43. Pro Tag drei Zustände führen: erledigt, bewusst ausgelassen (krank, Reise) und offen, wie bei Loop (Loop-FAQ).
- 44. Verpasste Routinen am nächsten Tag neu beginnen lassen und nie rot als überfällig zeigen (Microsoft-Forum).
- 45. Nachtragen für die letzten sieben Tage erlauben, damit vergessenes Loggen nicht wie ein verpasster Tag aussieht (Studie zu gebrochenen Serien).
- 47. Einen Pausenmodus mit Datum für Urlaub, Krankheit und Prüfungen anbieten, der Werte einfriert und Erinnerungen stummschaltet.
- 49. Eigene Erinnerungszeiten für Werktage und Wochenende erlauben, weil der beste Zeitpunkt davon abhing; der Effekt war klein (Bidargaddi u. a.).
- 53. Für feste Uhrzeiten genaue Wecker mit der automatisch erteilten Berechtigung nutzen, weil ungenaue bis zu einer Stunde später kommen (Android).
- 54. Nach Neustart, Zeitumstellung, App-Update und Sync alle Erinnerungen neu planen, weil Android sie beim Ausschalten löscht (Android).
- 55. Eine Seite „Erinnerungs-Check“ bauen, die Berechtigungen, Akku-Einstellung und nächsten Wecker zeigt und „Test in 1 Minute“ anbietet (Android: Akku-Stufen).
- 57. Nach Lücken „12 von 14 geplanten Tagen“ schreiben und nie „Serie verloren“, weil ein betonter Bruch die Nutzung senkt (Silverman & Barasch).
- 58. Diagramme auf eine eigene Verlaufsseite legen und auf „Heute“ höchstens den letzten Wert zeigen, weil keine der betrachteten ruhigen Apps dort Diagramme hat.
- 59. Gewicht als geglättete Trendlinie mit blassen Einzelpunkten zeichnen und fehlende Tage richtig einrechnen (Hacker's Diet).
- 63. Die Gewichtsanzeige ausblendbar machen und keine Kalorien zählen, weil solche Apps mit gestörtem Essverhalten zusammenhängen; die Ursache ist offen (Übersicht 2025).
- 64. Beim Krafttraining den letzten Wert über dem Eingabefeld zeigen und per Tipp übernehmen, wie Hevy (Hevy).
- 69. Aufgaben und Routinen direkt im Widget abhakbar machen; echte Kontrollkästchen gibt es dort seit Android 12 (Android).
- 70. Im Widget den Haken sofort zeigen und danach sicher speichern, weil Abhaken bei Todoist zeitweise unzuverlässig war (Änderungen 2026).
- 72. Die neuere Listentechnik für Widgets nutzen, weil neue Zeilen damit beim Scrollen ohne Verzögerung erscheinen (Android).
- 73. Im leeren Widget „Heute nichts offen“ zeigen (Android) und klein „Stand 14:05“ ergänzen, damit Veraltetes auffällt.
- 74. Das Widget um Mitternacht auffrischen, weil es sonst die Aufgaben von gestern zeigt.
- 75. In der App „Widget hinzufügen“ anbieten, solange keines liegt und der Startbildschirm es unterstützt (Android).
- 76. Eine hübsche Widget-Vorschau mit Beispieldaten statt privater Einträge liefern (Android).
- 78. Zwei Kacheln für die Schnelleinstellungen bauen, „Eintrag“ und „Timer“; mehr als zwei pro App empfiehlt Google nicht (Android).
- 79. Geteilten Text im vorausgefüllten Eingabeblatt öffnen, weil Google Bestätigen und Bearbeiten empfiehlt (Android), und bis zu vier Kurzbefehle am App-Symbol anbieten (Android).
- 80. Pro Eintrag und Aufgabe zusammenführen statt den Gesamtstand zu überschreiben und Löschungen als Merker mitschicken, damit Offline-Änderungen überleben.
- 81. Die Zwischenstation fortlaufende Versionsnummern vergeben lassen, weil Geräteuhren falsch gehen können.
- 82. Jeder Änderung eine eigene Kennung geben, damit doppelt Gesendetes folgenlos bleibt; Cloudflare verlangt für seine Wecker dieselbe Sorgfalt (Cloudflare).
- 83. Ehrlich anzeigen: wartende Änderungen, zuletzt gesendet, zuletzt empfangen, PC zuletzt gesehen; „gesendet“ heißt nicht „am PC angekommen“.
- 85. Auf dem Handy beim Öffnen, beim Zurückkehren und nach jeder Änderung abgleichen, weil sichtbare Apps keine Netzgrenzen haben (Android).
- 86. Den Sync-Schlüssel auf dem Handy mit dem Android-Schlüsselspeicher schützen, dessen Schlüssel nie in die App gelangen (Android).
- 90. Auf dem Sperrbildschirm nur neutrale Texte wie „1 Erinnerung fällig“ zeigen (Android) und Widget-Inhalte dort verbergen.
- 91. Eine freiwillige App-Sperre per Fingerabdruck oder PIN mit kurzer Schonzeit anbieten (Android); sie ist Sichtschutz, keine zusätzliche Verschlüsselung.
- 92. Jede Zeile als ein Element vorlesen lassen und Wischaktionen zusätzlich im TalkBack-Menü anbieten (Android).
- 94. Textkontrast von mindestens 4,5:1 und 3:1 für Bedienelemente einhalten (WCAG 2.2); nach eigener Rechnung bleibt Erledigtes bei 60 Prozent Deckkraft lesbar, bei 38 nicht (gerechnet mit Googles dunklen Standardfarben).
- 95. Nie nur über Farbe informieren: Überfälliges bekommt Symbol und Worte, Diagramme einen Satz als Zusammenfassung (WCAG 2.2).
- 96. Alles Antippbare mindestens 48 dp groß machen, besonders das Kästchen zum Abhaken (Android).
- 97. Ein helles Design zusätzlich anbieten, weil Normalsichtige darauf besser lesen (Nielsen Norman Group).
- 98. „Heute“ beim Start sofort aus dem Gerätespeicher zeigen und erst danach abgleichen, damit nichts das erste Bild blockiert (Android).
- 100. Updates nach Prüfung von Version und Signatur aus der App heraus einspielen; eine App darf sich unter Bedingungen ohne Rückfrage selbst aktualisieren (Android).

## In abgewandelter Form

- 5. Überfälliges als eine eingeklappte Zeile mit Zahl zeigen, denn ohne Zahl wirkt der Abschnitt leer (Nutzerblog). **So gebaut:** höchstens drei Zeilen, darunter „N weitere ansehen“.
- 14. Vibration nur beim Erledigen, beim Auslösen einer Wischgeste und bei Fehlern einsetzen, weil weniger hier mehr ist (Android). **So gebaut:** beim Abhaken und Wischen, nicht bei Fehlern.
- 23. Eine angefangene Zeile als Entwurf aufheben, weil getippter Text sonst beim Schließen verloren geht; Todoist warnt inzwischen auf iOS davor (Änderungen 2026). **So gebaut:** übersteht das Schließen des Blatts, nicht das Beenden der App.
- 26. Trainingszeilen wie „Bankdrücken 82,5 kg 3x5“ in Werte zerlegen und Unklares als normale Notiz speichern; ein Entwurf bestand neun Beispiele. **So gebaut:** frühere Werte derselben Übung stehen beim Log; zerlegt wird nichts.
- 30. Über Überfälligem „Alle auf heute“ und „Datum wählen“ anbieten, jeweils mit Rückgängig (Todoist). **So gebaut:** alle auf heute; ein anderes Datum für mehrere geht über die Auswahl.
- 48. Offene Punkte zu höchstens drei Meldungen am Tag bündeln, weil das im Versuch mit 237 Personen Stress senkte (Fitz u. a.). **So gebaut:** gleichzeitige Routinen kommen als eine Meldung, dazu Morgen- und Abendblick; keine feste Obergrenze.
- 51. „Erledigt“, „In 1 Stunde“ und „Morgen“ direkt in die Meldung legen; mehr als drei Knöpfe erlaubt Android nicht (Android). **So gebaut:** Erledigt, In 30 Minuten, Auslassen.
- 62. Ein Zieldatum nur als Spanne nennen und erst ab zehn Messungen über drei Wochen. **So gebaut:** als Spanne, ab sechs Messungen über zwei Wochen.
- 66. Beim Lernen zuerst Tage pro Fach zählen und dann Stunden, weil verteiltes Lernen dem geballten überlegen ist (Mawson & Kang). **So gebaut:** Tage vor Stunden, aber nicht je Fach.
- 68. Sonntags einen Rückblick mit höchstens sieben Zeilen erzeugen, der in einem konkreten Plan endet; zum Format selbst gibt es keine Studie. **So gebaut:** Rückblick ja, ohne Plan für die nächste Woche.
- 71. Drei Größen mitliefern, zwischen denen das System selbst umschaltet, ohne die App zu wecken (Android). **So gebaut:** zwei Größen statt drei.
- 77. Farben und Ecken des Systems übernehmen, damit das Widget zum übrigen Startbildschirm passt (Android). **So gebaut:** Ecken vom System, Farben von Basalt.
- 87. Jede verschlüsselte Nachricht fest an Gerät und Version binden und Wiederholtes ablehnen, damit niemand Nachrichten vertauscht oder erneut einspielt. **So gebaut:** fest an ihre Kennung gebunden, Wiederholtes zählt nicht; nicht an ein Gerät.
- 89. Nachrichten auf der Zwischenstation nach etwa 30 Tagen löschen (Cloudflare) und „Entkoppeln und alles löschen“ anbieten. **So gebaut:** nach 60 statt 30 Tagen; kein Knopf „alles löschen“.
- 50. Eine Erinnerung verschlucken, wenn die Routine oder ein passendes Training schon eingetragen ist. **So gebaut:** nur wenn die Routine selbst abgehakt ist, nicht bei einem ähnlichen Training.
- 60. Nur volle Wochen miteinander vergleichen, weil das Gewicht einem Wochenrhythmus folgt (Orsama u. a.). **So gebaut:** beim Training zählt dieselbe Zahl Wochentage; das Gewicht vergleicht geglättete Werte über bis zu vier Wochen.
- 93. Zeilen mit der Schrift wachsen lassen und jede Seite bei 200 Prozent Schriftgröße prüfen (Android 14). **So gebaut:** geprüft bei 200 Prozent: Heute, Aufgaben und das Blatt zum Loggen.

## Bewusst offen

- 2. Nur vier Abstände verwenden (4, 8, 16, 24 dp), weil Nähe Zusammengehöriges ohne Linien und Kästen zeigt (Material). **Warum:** vier feste Abstände bringen dir keinen sichtbaren Vorteil.
- 8. Abgehaktes ein bis zwei Sekunden durchgestrichen stehen lassen, bevor es wandert; andere Apps verzögern ebenfalls (Bonobo Labs), die Dauer ist eine Einschätzung. **Warum:** stattdessen fünf Sekunden lang „Zurück“.
- 13. Das ruhige Standard-Bewegungsschema für die ganze App einschalten, weil es für Werkzeuge gedacht ist (Material). **Warum:** die App hat kaum Bewegung, die man beruhigen müsste.
- 19. Nach „#“ die Lebensbereiche vorschlagen, zuletzt benutzte zuerst (Todoist bietet Vorhandenes beim Tippen an). **Warum:** neue Aufgaben landen in der Tagesnotiz, nicht in einem Bereich.
- 22. Vorlagen mit Lücken anbieten, etwa „Paddeln {km} km, {min} min“, mit dem Cursor in der ersten Lücke. **Warum:** deine häufigen Logs als Knöpfe decken das meiste ab.
- 39. Die Schreibweise von Obsidian Tasks genau einhalten und unbekannte Teile einer Zeile nie anfassen, weil schon falsche Leerzeichen stören (Tasks-Dokumentation). **Warum:** deine Notizen nutzen ein eigenes Datumsformat, nicht das des Tasks-Plugins.
- 41. Einen Abschnitt „Später heute“ am Ende anbieten, der sichtbar ist und trotzdem nicht drängt (Cultured Code). **Warum:** erst sinnvoll, wenn „Heute“ zu voll wird.
- 46. Routinen als „Wenn …, dann …“ mit kürzerer Ausweichversion anlegen; solche Pläne halfen über 642 Tests hinweg (Sheeran u. a.). **Warum:** bräuchte eine neue Schreibweise in deiner Notiz „Routinen“.
- 52. Nach drei ignorierten Erinnerungen einmal fragen (andere Zeit, stumm, Pause) und nie nachlegen, weil Meldungen das Aufhören nicht hinauszögerten (Bell u. a.). **Warum:** erst, wenn sich zeigt, dass du Erinnerungen wegwischst.
- 56. Einen langsam wandernden Gewohnheitswert als Hauptzahl zeigen und die längste Serie nur auf Wunsch; Formel bekannt, Code wegen der Lizenz selbst schreiben (Loop). **Warum:** „14 von 21“ sagt dasselbe verständlicher.
- 61. Beim Zunehmen einen Zielbereich von 0,25 bis 0,5 Prozent pro Woche einzeichnen; die Autoren beklagen selbst fehlende große Studien (Iraki u. a.). **Warum:** schwache Belege, und ein Zielbereich kann Druck machen.
- 65. Anstrengung von 0 bis 10 mal Minuten als gemeinsame Wochenlast führen (Haddad u. a.); für Wildwasser wurde keine Prüfung gefunden. **Warum:** für Wildwasser nicht geprüft, zusätzliche Eingabe.
- 67. Bei Videos Veröffentlichungen gegen ein Wochenziel zählen und nicht Aufrufe; zwei bis fünf Beiträge pro Woche schnitten bei TikTok besser ab (Buffer-Auswertung). **Warum:** Ziele je Kanal müsstest du erst festlegen.
- 84. Den PC über eine ruhende Dauerverbindung benachrichtigen statt ihn ständig nachfragen zu lassen, mit seltenem Nachfragen als Netz (Cloudflare). **Warum:** der PC fragt jetzt alle vier Sekunden, solange die App offen ist; das reicht.
- 88. Den Kopplungscode nach wenigen Minuten ablaufen lassen, nur einmal annehmen und danach auf beiden Geräten ein Kurzzeichen vergleichen. **Warum:** der Code lässt sich mit -Neu jederzeit ungültig machen.
- 99. Die verkleinerte, optimierte Fassung ausliefern (Android) und genau diese testen, weil Fehler oft erst dort auftreten. **Warum:** die verkleinerte Fassung kann ich ohne Gerät nicht sicher testen.
