%include "macros/mstd_setup.sas";
%include "macros/m_derive_flags.sas";

proc sort data=sdtm.vs out=work.vs_srt;
   by usubjid;
run;

data work.advs_pre;
   merge work.vs_srt (in=invs)
         adam.adsl   (in=inadsl keep=usubjid trt01p trt01pn saffl trtsdt age agegr1 sex);
   by usubjid;
   if invs and inadsl;

   astdt = input(vsdtc, yymmdd10.);
   aval  = vsstresn;
   param = catx(" ", vstest, cats("(", vsstresu, ")"));

   /* --- severity recode: duplicated verbatim from 06_adam_adae.sas --- */
   length aesevn 8 sevcat $ 20;
   if aesev = "MILD" then do;
      aesevn = 1;
      sevcat = "Grade 1";
   end;
   else if aesev = "MODERATE" then do;
      aesevn = 2;
      sevcat = "Grade 2";
   end;
   else if aesev = "SEVERE" then do;
      aesevn = 3;
      sevcat = "Grade 3";
   end;
   else do;
      aesevn = .;
      sevcat = "Not Graded";
   end;

   if astdt ne . and trtsdt ne . and astdt >= trtsdt then _emergent = 1;
   else _emergent = 0;
   /* --- end duplicated block --- */

   if visitnum = 1 then ablfl = "Y";
   else ablfl = "";
run;

%derive_flags(inds=work.advs_pre, outds=adam.advs);
