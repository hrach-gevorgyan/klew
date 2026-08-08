/*****************************************************************************/
/* l_16_2_4_1_conmeds.sas - Listing of Concomitant Medications             */
/* ADAM.ADCM -> l_16_2_4_1_conmeds.rtf                                      */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sort data=adam.adcm out=work.cm;
	by trt01p usubjid astdt;
run;

%m_std_open(dest="output/listings/l_16_2_4_1_conmeds.rtf", title1=%str(Listing 16.2.4.1  Concomitant Medications (Safety Population)));

proc report data=work.cm nowd;
	column trt01p usubjid cmtrt cmdecod astdt aendt;
	define trt01p  / order "Treatment" format=$trtf.;
	define usubjid / order "Subject";
	define cmtrt     / display "Verbatim Term";
	define cmdecod   / display "WHO-DD Preferred Term";
	define astdt      / display "Start Date" format=date9.;
	define aendt       / display "End Date" format=date9.;
run;

%m_std_close;
