/*----------------------------------------------------------------------------
  Macro     : %standard_output
  Purpose   : Open an ODS RTF destination with the study's standard titles and
              footnotes, run the caller's report, and close cleanly.
  Parameters:
    report= (required) name of a macro that produces the report body
    file=   (required) output file stem, written to the TFL library path
    title2= (required) table title, second line
  Notes     : The caller supplies the report as a macro name so that this macro
              owns the ODS wrapper and nothing else.
  Example   : %standard_output(report=ae_body, file=t_ae_summary,
                               title2=%str(Adverse Events))
  ----------------------------------------------------------------------------*/

%macro standard_output(report=, file=, title2=);

   %if %length(&report) = 0 or %length(&file) = 0 %then %do;
      %put ERROR: %nrstr(%standard_output) requires report= and file=.;
      %return;
   %end;

   ods listing close;
   ods rtf file="&study_root/tfl/&file..rtf" style=journal;

   title1 "Study &studyid";
   title2 "&title2";
   footnote1 "Data cutoff: &cutoff";

   %&report;

   ods rtf close;
   ods listing;
   title;
   footnote;

%mend standard_output;
