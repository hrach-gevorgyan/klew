/*----------------------------------------------------------------------------
  Program   : 04_adam_adae.sas
  Study     : ABC-001
  Purpose   : Adverse event analysis dataset.
  Inputs    : SDTM.AE, ADAM.ADSL
  Outputs   : ADAM.ADAE
  Notes     : Treatment-emergent is defined as onset on or after first dose,
              per the SAP. Subjects with no AEs are intentionally absent.
  ----------------------------------------------------------------------------*/

%include "config/study_setup.sas";

data adam.adae;
   merge sdtm.ae   (in=inae)
         adam.adsl (in=inadsl keep=usubjid trt01p trt01pn saffl ittfl trtsdt);
   by usubjid;

   if inae and inadsl;

   attrib astdt  length = 8    label = "Analysis Start Date"     format = date9.
          aesevn length = 8    label = "Severity (N)"
          trtemfl length = $ 1 label = "Treatment Emergent Flag";

   astdt = input(aestdtc, yymmdd10.);

   select (aesev);
      when ("MILD")     aesevn = 1;
      when ("MODERATE") aesevn = 2;
      when ("SEVERE")   aesevn = 3;
      otherwise         aesevn = .;
   end;

   if saffl = "Y" and not missing(astdt) and not missing(trtsdt)
      and astdt >= trtsdt then trtemfl = "Y";
   else trtemfl = "N";
run;

/* Sorted by subject then onset for the listing, and separately by treatment
   and term for the summary. Different keys, different purposes. */
proc sort data=adam.adae;
   by usubjid astdt aedecod;
run;
