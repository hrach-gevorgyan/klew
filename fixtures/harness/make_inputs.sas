/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : make_inputs.sas
  Purpose  : Build the synthetic raw extracts the runnable fixtures read.
  Input    : none — the data is in datalines below
  Output   : RAW.DEMOG, RAW.AELOG

  This is test scaffolding, not a fixture. Klew never analyses it: it sits
  in fixtures/harness/, outside every project directory.

  24 subjects across 3 sites and 2 arms, and 31 adverse events. Small
  enough to check a count by hand, large enough that a PROC FREQ has more
  than one cell. Every value is invented.

  Deliberate content, needed by programs downstream:
    - subject 1019 has treatment_code "XXX", which no program maps, so
      ARM falls to "Not Assigned". simple_study/04_adam_adsl.sas has a
      branch for it.
    - subject 1023 has no firstdosedate, so RFSTDTC is blank and the
      safety population flag is "N".
    - two AEs have no resolution_date — ongoing events, which is normal
      and must not break a date conversion.
    - one AE term is mixed case with trailing blanks, so the STRIP and
      UPCASE in 03_sdtm_ae.sas have something to do.
  ----------------------------------------------------------------------*/

data raw.demog;
   length siteid $ 6 gender $ 1 treatment_code $ 8;
   informat birthdate consentdate firstdosedate yymmdd10.;
   format   birthdate consentdate firstdosedate yymmdd10.;
   input subject_number siteid $ gender $ treatment_code $
         birthdate consentdate firstdosedate;
   datalines;
1001 SITE01 M PBO   1968-03-14 2023-01-09 2023-01-16
1002 SITE01 F DRUGX 1975-11-02 2023-01-10 2023-01-17
1003 SITE01 M DRUGX 1959-07-21 2023-01-12 2023-01-19
1004 SITE01 F PBO   1982-05-30 2023-01-16 2023-01-23
1005 SITE01 M PBO   1971-09-08 2023-01-18 2023-01-25
1006 SITE01 F DRUGX 1990-02-17 2023-01-23 2023-01-30
1007 SITE02 M DRUGX 1963-12-05 2023-02-01 2023-02-08
1008 SITE02 F PBO   1978-06-24 2023-02-02 2023-02-09
1009 SITE02 M PBO   1955-04-11 2023-02-06 2023-02-13
1010 SITE02 F DRUGX 1986-08-19 2023-02-08 2023-02-15
1011 SITE02 M DRUGX 1973-01-27 2023-02-13 2023-02-20
1012 SITE02 F PBO   1969-10-03 2023-02-15 2023-02-22
1013 SITE02 M PBO   1994-07-12 2023-02-20 2023-02-27
1014 SITE03 F DRUGX 1961-03-29 2023-03-01 2023-03-08
1015 SITE03 M PBO   1980-11-16 2023-03-02 2023-03-09
1016 SITE03 F DRUGX 1957-05-08 2023-03-06 2023-03-13
1017 SITE03 M DRUGX 1988-09-23 2023-03-08 2023-03-15
1018 SITE03 F PBO   1966-02-14 2023-03-13 2023-03-20
1019 SITE03 M XXX   1977-08-07 2023-03-15 2023-03-22
1020 SITE03 F DRUGX 1992-12-01 2023-03-20 2023-03-27
1021 SITE03 M PBO   1964-06-18 2023-03-22 2023-03-29
1022 SITE03 F DRUGX 1985-01-05 2023-03-27 2023-04-03
1023 SITE03 M PBO   1972-04-26 2023-03-29 .
1024 SITE03 F DRUGX 1959-10-11 2023-04-03 2023-04-10
;
run;

data raw.aelog;
   length siteid $ 6 event_text $ 200 coded_term $ 100
          severity $ 10 serious_flag $ 1;
   informat onset_date resolution_date yymmdd10.;
   format   onset_date resolution_date yymmdd10.;
   input subject_number siteid $ onset_date resolution_date
         severity $ serious_flag $ event_text & $60. / coded_term & $60.;
   datalines;
1001 SITE01 2023-01-20 2023-01-24 MILD N Headache
HEADACHE
1001 SITE01 2023-02-03 2023-02-11 MODERATE N Nausea after dosing
NAUSEA
1002 SITE01 2023-01-22 2023-01-29 MILD N Fatigue
FATIGUE
1002 SITE01 2023-02-14 . MODERATE N Joint pain in both knees
ARTHRALGIA
1003 SITE01 2023-01-25 2023-02-02 SEVERE Y Chest pain
CHEST PAIN
1004 SITE01 2023-01-30 2023-02-04 MILD N   Mild Headache
HEADACHE
1005 SITE01 2023-02-01 2023-02-06 MILD N Dizziness on standing
DIZZINESS
1006 SITE01 2023-02-05 2023-02-13 MODERATE N Rash on forearm
RASH
1007 SITE02 2023-02-12 2023-02-19 MILD N Headache
HEADACHE
1007 SITE02 2023-03-01 2023-03-07 MILD N Insomnia
INSOMNIA
1008 SITE02 2023-02-14 2023-02-20 MODERATE N Nausea
NAUSEA
1009 SITE02 2023-02-18 2023-03-02 SEVERE Y Atrial fibrillation
ATRIAL FIBRILLATION
1010 SITE02 2023-02-21 2023-02-26 MILD N Fatigue
FATIGUE
1011 SITE02 2023-02-25 2023-03-05 MODERATE N Back pain
BACK PAIN
1012 SITE02 2023-02-27 2023-03-04 MILD N Headache
HEADACHE
1013 SITE02 2023-03-04 2023-03-12 MODERATE N Cough
COUGH
1014 SITE03 2023-03-12 2023-03-18 MILD N Fatigue
FATIGUE
1015 SITE03 2023-03-14 2023-03-21 MODERATE N Nausea
NAUSEA
1016 SITE03 2023-03-17 2023-03-24 MILD N Dizziness
DIZZINESS
1017 SITE03 2023-03-19 2023-03-28 SEVERE Y Syncope
SYNCOPE
1017 SITE03 2023-04-02 2023-04-09 MILD N Headache
HEADACHE
1018 SITE03 2023-03-24 2023-03-30 MODERATE N Rash
RASH
1019 SITE03 2023-03-26 2023-04-01 MILD N Fatigue
FATIGUE
1020 SITE03 2023-03-31 2023-04-06 MILD N Headache
HEADACHE
1021 SITE03 2023-04-02 2023-04-08 MODERATE N Back pain
BACK PAIN
1022 SITE03 2023-04-07 . MILD N Insomnia
INSOMNIA
1024 SITE03 2023-04-14 2023-04-20 MODERATE N Nausea
NAUSEA
1024 SITE03 2023-04-22 2023-04-29 MILD N Cough
COUGH
1003 SITE01 2023-02-20 2023-02-27 MILD N Fatigue
FATIGUE
1010 SITE02 2023-03-10 2023-03-16 MODERATE N Headache
HEADACHE
1016 SITE03 2023-04-01 2023-04-05 MILD N Cough
COUGH
;
run;

proc sort data=raw.demog; by subject_number; run;
proc sort data=raw.aelog; by subject_number onset_date; run;
