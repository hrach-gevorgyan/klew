/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 05_adam_adae.sas
  Purpose  : Adverse event analysis dataset.
  Input    : SDTM.AE, ADAM.ADSL
  Output   : ADAM.ADAE
  ----------------------------------------------------------------------*/

proc sort data=sdtm.ae out=ae_sorted;
   by usubjid;
run;

data adam.adae;
   merge ae_sorted (in=inae)
         adam.adsl (in=inadsl keep=usubjid trt01p trt01pn saffl age agegr1 sex);
   by usubjid;

   if inae and inadsl;

   length aesevn 8 trtemfl $ 1;

   if aesev = "MILD" then aesevn = 1;
   else if aesev = "MODERATE" then aesevn = 2;
   else if aesev = "SEVERE" then aesevn = 3;
   else aesevn = .;

   if saffl = "Y" and aestdtc ne " " then trtemfl = "Y";
   else trtemfl = "N";
run;

proc sort data=adam.adae;
   by usubjid aestdtc aedecod;
run;
