/*----------------------------------------------------------------------------
  Macro    : %std_foot
  Purpose  : The footnote block every output carries.
  Params   : text=  study-specific footnote, optional
  Example  : %std_foot(text=Percentages use the number of subjects in the population as denominator.);
  ----------------------------------------------------------------------------
  Sets footnotes and nothing else. Like %std_titles it reads no data.
  ----------------------------------------------------------------------------*/
%macro std_foot(text=);

   %if %length(&text) %then %do;
      footnote1 j = l "&text";
      footnote2 j = l "Source: &_sasprogramfile  Cut: &cutdate";
   %end;
   %else %do;
      footnote1 j = l "Source: &_sasprogramfile  Cut: &cutdate";
   %end;

%mend std_foot;
